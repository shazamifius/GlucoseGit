//! **Reconnaître une poussée dans un geste**, le sien ou celui d'un autre, d'aujourd'hui ou de l'histoire.
//!
//! Rien n'y est marqué : un geste dit qu'un nœud a grandi et que d'autres ont bougé. On rejoue la loi
//! ([`super::super::pousser`]) sur les seuls nœuds touchés ; ceux qui sont exactement là où elle les met ont été
//! poussés, les autres ont été posés là par quelqu'un. Jamais une poussée devinée.

use super::super::journal::Edit;
use super::super::pousser::pousser_en_ecrivant;
use super::super::Store;
use super::lire::{dans_l_ordre, habiller, lire, Touche, Touches};
use super::rendre::{calculer, partis, Retour};
use super::vue::{Noeud, Vue};
use super::{Lien, Pose, Poussees, Tableau};
use crate::geometry::Rect;
use crate::monde::{meme_boite, meme_place, pareils};
use crate::types::{Board, Project};
use std::collections::{HashMap, HashSet};

/// Le pas d'une boîte à l'autre, si elles ont la même taille.
fn pas(a: Rect, b: Rect) -> Option<(f64, f64)> {
    let taille = pareils(a.width, b.width) && pareils(a.height, b.height);
    taille.then_some((b.left - a.left, b.top - a.top))
}

fn glissee(r: Rect, (dx, dy): (f64, f64)) -> Rect {
    Rect {
        left: r.left + dx,
        top: r.top + dy,
        ..r
    }
}

/// **Ceux que la loi a poussés dans ce geste**, et leur lien ; le moment reste à dire.
pub(super) fn pousses_par_la_loi(touches: &Touches, table: &Tableau) -> HashMap<String, Lien> {
    let mut pousses = HashMap::new();
    let mut grandis: Vec<(usize, &str)> = (touches.iter())
        .filter(|(_, t)| t.boites().is_some_and(|(a, b)| pas(a, b).is_none()))
        .map(|(id, _)| (profondeur(touches, id), id.as_str()))
        .collect();
    if grandis.is_empty() {
        return pousses;
    }
    // Le plus profond d'abord : ce qui a grandi autour de lui a grandi par lui.
    grandis.sort_unstable_by(|a, b| b.cmp(a));
    for (_, id) in grandis {
        if pousses.contains_key(id) {
            continue;
        }
        // Depuis les places d'origine que la table connaît — une saisie pousse ligne après ligne, toujours
        // depuis le même départ —, ou depuis celles d'avant ce geste. À égalité, les places d'origine.
        let connues = origines_connues(touches, table, id);
        let trouves = [HashMap::new(), connues]
            .into_iter()
            .map(|origines| rejouer(touches, id, &origines))
            .max_by_key(HashMap::len);
        for (qui, lien) in trouves.unwrap_or_default() {
            pousses.entry(qui).or_insert(lien);
        }
    }
    pousses
}

/// Combien de membranes touchées le contiennent.
fn profondeur(touches: &Touches, id: &str) -> usize {
    let mere = |id: &str| {
        let etat = touches.get(id)?.avant.as_ref()?;
        etat.membrane.as_deref()
    };
    let (mut n, mut ici) = (0, mere(id));
    while let Some(m) = ici.filter(|_| n <= touches.len()) {
        n += 1;
        ici = mere(m);
    }
    n
}

/// D'où `pousseur` avait déjà poussé ces nœuds, et sa boîte d'alors.
fn origines_connues(
    touches: &Touches,
    table: &Tableau,
    pousseur: &str,
) -> HashMap<String, (Rect, u64)> {
    let mut origines = HashMap::new();
    let Some((lui, _)) = touches.get(pousseur).and_then(|t| t.boites()) else {
        return origines;
    };
    let mut des_siens: Vec<&Lien> = Vec::new();
    for (id, t) in dans_l_ordre(touches) {
        let Some(avant) = &t.avant else { continue };
        let ici = (avant.boite, avant.membrane.as_deref());
        let lien = (table.lien(id, ici, u64::MAX))
            .filter(|l| l.pousseur == pousseur && meme_boite(l.pousseur_apres, lui));
        if let Some(l) = lien {
            origines.insert(id.clone(), (l.avant, l.depuis));
            des_siens.push(l);
        }
    }
    if let Some(premier) = des_siens.iter().min_by_key(|l| l.depuis) {
        origines.insert(
            pousseur.to_string(),
            (premier.pousseur_avant, premier.depuis),
        );
    }
    origines
}

/// **La loi rejouée** pour ce qui a grandi : ceux qui sont là où elle les met.
fn rejouer(
    touches: &Touches,
    id: &str,
    origines: &HashMap<String, (Rect, u64)>,
) -> HashMap<String, Lien> {
    let noeuds: Vec<Noeud<'_>> = (dans_l_ordre(touches).into_iter())
        .filter_map(|(qui, t)| {
            let (avant, _) = t.boites()?;
            Some(Noeud {
                id: qui,
                boite: origines.get(qui).map_or(avant, |o| o.0),
                membrane: t.avant.as_ref()?.membrane.as_deref(),
                titre: t.titre.as_deref(),
                marge: t.marge,
                mur: false,
            })
        })
        .collect();
    let Some((_, neuve)) = touches.get(id).and_then(|t| t.boites()) else {
        return HashMap::new();
    };
    // Qui pousse à cet étage, sa boîte de départ et celle d'où il pousse.
    let Some(premier) = noeuds.iter().find(|n| n.id == id) else {
        return HashMap::new();
    };
    let (mut qui, mut la) = (*premier, neuve);
    let mut liens = HashMap::new();
    for (rang, boite) in pousser_en_ecrivant(&noeuds, id, neuve) {
        let n = noeuds[rang];
        let lien = Lien {
            pousseur: qui.id.to_string(),
            pousseur_avant: qui.boite,
            pousseur_apres: la,
            avant: n.boite,
            apres: boite,
            membrane: n.membrane.map(str::to_string),
            moment: 0,
            remplace: None,
            depuis: origines.get(n.id).map_or(0, |o| o.1),
        };
        if qui.membrane == Some(n.id) {
            // Sa membrane a grandi : c'est elle qui pousse à l'étage au-dessus.
            (qui, la) = (n, boite);
        }
        let y_est = |t: &(Rect, Rect)| meme_boite(t.1, boite);
        if touches[n.id].boites().is_some_and(|t| y_est(&t)) {
            liens.entry(n.id.to_string()).or_insert(lien);
        }
    }
    liens
}

impl Poussees {
    /// **Suit ces gestes**, dans l'ordre, chacun avec ce qu'il est (le pas d'une saisie, ou non) ; `projet` est le document après le dernier, et `ouvert` ce qu'un geste
    /// encore en cours y a déjà écrit.
    pub(super) fn suivre(&mut self, projet: &Project, gestes: &[(&[Edit], bool)], ouvert: &[Edit]) {
        let mut tous: Vec<&[Edit]> = gestes.iter().map(|g| g.0).collect();
        tous.push(ouvert);
        let mut lus = lire(projet, &tous);
        lus.truncate(gestes.len());
        let dernier = gestes.len().checked_sub(1).filter(|_| ouvert.is_empty());
        for (rang, geste) in lus.into_iter().enumerate() {
            self.moment += 1;
            for (board, mut touches) in geste {
                let Some(b) = projet.boards.iter().find(|b| b.id == board) else {
                    continue;
                };
                habiller(b, &mut touches);
                // Seul le dernier geste se compare au document : les autres ont été suivis d'un autre.
                let document = (dernier == Some(rang)).then_some(b);
                self.un_geste(&board, &touches, document);
                let table = self.tableaux.entry(board).or_default();
                table.suivre_les_hauteurs(&touches, gestes[rang].1, self.moment);
            }
        }
    }

    fn un_geste(&mut self, board: &str, touches: &Touches, document: Option<&Board>) {
        let moment = self.moment;
        let rien = Tableau::default();
        let table = self.tableaux.get(board).unwrap_or(&rien);
        let mut liens = pousses_par_la_loi(touches, table);
        let dedans = emportes_par_leur_membrane(touches, &liens);
        // Un pousseur glissé de peu et ceux qu'il repousse vont souvent du même pas : la loi du retour les reconnaît
        // d'abord, et ce qu'elle n'explique pas a été emporté.
        let deja_dits = |id: &str| liens.contains_key(id) || dedans.contains_key(id);
        let (repousses, rendus) = document
            .map(|b| rendus_par_la_loi(b, touches, table, &deja_dits))
            .unwrap_or_default();
        liens.extend(repousses);
        let mut emportes = emportes_par_leur_pousseur(touches, &liens, table);
        emportes.extend(dedans);
        // Une saisie qui raccourcit rend aussi leur place à ceux qu'elle poussait : pas plus une main.
        let revenu = |id: &str, t: &Touche| {
            let (avant, apres) = (t.avant.as_ref()?, t.apres.as_ref()?);
            let lien = table.lien(id, (avant.boite, avant.membrane.as_deref()), u64::MAX)?;
            Some(meme_boite(lien.avant, apres.boite))
        };
        let revenus: HashSet<String> = (touches.iter())
            .filter(|(id, t)| rendus.contains(*id) || revenu(id, t) == Some(true))
            .map(|(id, _)| id.clone())
            .collect();
        let table = self.tableaux.entry(board.to_string()).or_default();
        for (id, pas) in &emportes {
            table.emporter(id, *pas, touches, moment);
        }
        for (id, t) in touches {
            let Some(apres) = &t.apres else { continue };
            if !emportes.contains_key(id) && !liens.contains_key(id) {
                let place = apres.boite;
                let rendu = revenus.contains(id);
                table.poses.insert(
                    id.clone(),
                    Pose {
                        moment,
                        place,
                        rendu,
                    },
                );
            }
        }
        for (id, mut lien) in liens {
            lien.moment = moment;
            if lien.depuis == 0 {
                lien.depuis = moment;
            }
            let (qui, la) = (lien.pousseur.clone(), lien.avant);
            table.lier(&id, lien, |l| l.pousseur == qui && meme_boite(l.avant, la));
        }
    }
}

impl Tableau {
    /// **Emporté avec son pousseur, ou dans sa membrane** : ses liens et sa pose glissent du même pas.
    fn emporter(&mut self, id: &str, pas: (f64, f64), touches: &Touches, moment: u64) {
        let Some(avant) = touches.get(id).and_then(|t| t.avant.as_ref()) else {
            return;
        };
        if let Some(p) = (self.poses.get_mut(id)).filter(|p| meme_place(p.place, avant.boite)) {
            p.place = glissee(p.place, pas);
        }
        let mut chaine: Vec<Lien> = Vec::new();
        let mut lien = self.lien(id, (avant.boite, avant.membrane.as_deref()), u64::MAX);
        while let Some(l) = lien {
            chaine.push(l.clone());
            lien = self.lien(id, (l.avant, l.membrane.as_deref()), l.moment);
        }
        for l in chaine.into_iter().rev() {
            let copie = Lien {
                pousseur_avant: glissee(l.pousseur_avant, pas),
                pousseur_apres: glissee(l.pousseur_apres, pas),
                avant: glissee(l.avant, pas),
                apres: glissee(l.apres, pas),
                remplace: None,
                ..l.clone()
            };
            self.lier(id, copie, |autre| *autre == l);
            // `lier` compte le temps par le lien : celui-ci garde le sien, l'ancien s'oublie d'après ce geste.
            if let Some(ancien) = (self.liens.get_mut(id)).and_then(|v| {
                v.iter_mut()
                    .find(|x| x.moment == l.moment && meme_boite(x.apres, l.apres))
            }) {
                ancien.remplace = Some(moment);
            }
        }
    }
}

/// Le pas d'un nœud touché qui a glissé sans changer de taille.
fn pas_de(touches: &Touches, id: &str) -> Option<(f64, f64)> {
    let (a, b) = touches.get(id)?.boites()?;
    pas(a, b).filter(|_| !meme_place(a, b))
}

fn du_meme_pas(touches: &Touches, id: &str, (dx, dy): (f64, f64)) -> bool {
    pas_de(touches, id).is_some_and(|p| pareils(p.0, dx) && pareils(p.1, dy))
}

/// **Ceux que leur membrane a emportés** en glissant, et de quel pas.
fn emportes_par_leur_membrane(
    touches: &Touches,
    liens: &HashMap<String, Lien>,
) -> HashMap<String, (f64, f64)> {
    (touches.iter())
        .filter(|(id, _)| !liens.contains_key(*id))
        .filter_map(|(id, t)| {
            let pas = pas_de(touches, id)?;
            let (avant, apres) = (t.avant.as_ref()?, t.apres.as_ref()?);
            let mere = (avant.membrane.as_deref()).filter(|_| avant.membrane == apres.membrane)?;
            du_meme_pas(touches, mere, pas).then(|| (id.clone(), pas))
        })
        .collect()
}

/// **Ceux qui ont glissé avec leur pousseur**, pris ensemble par la même main.
fn emportes_par_leur_pousseur(
    touches: &Touches,
    liens: &HashMap<String, Lien>,
    table: &Tableau,
) -> HashMap<String, (f64, f64)> {
    (touches.iter())
        .filter(|(id, _)| !liens.contains_key(*id))
        .filter_map(|(id, t)| {
            let (pas, avant) = (pas_de(touches, id)?, t.avant.as_ref()?);
            let ici = (avant.boite, avant.membrane.as_deref());
            let lien = table.lien(id, ici, u64::MAX)?;
            du_meme_pas(touches, &lien.pousseur, pas).then(|| (id.clone(), pas))
        })
        .collect()
}

/// **Ceux que le retour a remis là** : refait sur le document d'après, il les dit, et le lien de ceux qu'un obstacle a
/// arrêtés en chemin. Un nœud qui n'est pas là où il le met n'a pas été rendu par cette loi.
fn rendus_par_la_loi(
    b: &Board,
    touches: &Touches,
    table: &Tableau,
    deja_dits: &dyn Fn(&str) -> bool,
) -> (HashMap<String, Lien>, HashSet<String>) {
    let rendus: HashSet<&str> = (touches.iter())
        .filter(|(id, _)| !deja_dits(id))
        .filter(|(id, t)| {
            let avant = t.avant.as_ref().filter(|_| t.apres.is_some());
            avant.is_some_and(|e| {
                let ici = (e.boite, e.membrane.as_deref());
                table.lien(id, ici, u64::MAX).is_some()
            })
        })
        .map(|(id, _)| id.as_str())
        .collect();
    let mut partis = partis(touches, table);
    partis.retain(|p| !rendus.contains(p.as_str()));
    if partis.is_empty() {
        return Default::default();
    }
    let mut vue = Vue::de(b);
    for id in &rendus {
        if let (Some(r), Some(avant)) = (vue.rang(id), &touches[*id].avant) {
            vue.noeuds[r].boite = avant.boite;
        }
    }
    let en_main = |id: &str| touches.contains_key(id) && !rendus.contains(id);
    let etages = calculer(&mut vue, table, &partis, &en_main);
    let mut remis: Vec<Retour> = etages.into_iter().flatten().collect();
    remis.retain(|r| match touches.get(&r.id) {
        Some(t) => (t.apres.as_ref()).is_some_and(|la| meme_boite(la.boite, r.vers)),
        // Personne n'y a touché : il n'a pu que rester où il est, tenu par un autre.
        None => r.sur_place,
    });
    let tous = remis.iter().map(|r| r.id.clone()).collect();
    let arretes = (remis.into_iter())
        .filter_map(|r| {
            let repousse = r.repousse?;
            let la = &vue.noeuds[vue.rang(&r.id)?];
            let lien = Lien {
                pousseur: repousse.obstacle,
                pousseur_avant: repousse.boite,
                pousseur_apres: repousse.boite,
                avant: repousse.origine,
                apres: r.vers,
                membrane: la.membrane.map(str::to_string),
                moment: 0,
                remplace: None,
                depuis: repousse.depuis,
            };
            Some((r.id, lien))
        })
        .collect();
    (arretes, tous)
}

impl Store {
    /// **La table rattrape la file du journal** : les gestes écrits depuis la dernière fois, d'ici ou d'ailleurs.
    pub(in crate::store) fn suivre_les_poussees(&mut self) {
        let Store {
            journal,
            project,
            poussees,
            ..
        } = self;
        let (gestes, ouvert) = journal.a_suivre();
        if !gestes.is_empty() {
            poussees.suivre(project, &gestes, ouvert);
            journal.tout_est_suivi();
        }
    }
}
