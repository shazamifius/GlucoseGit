//! **Le singe du secret** : deux ou trois personnes ont chacune ses rideaux personnels dans la même membrane — la troisième
//! peut être un second appareil de la première. Elles y écrivent, y posent un dossier, en ouvrent un autre, retirent la
//! membrane de tous, défont avant ou après que la lettre parte, écrivent au tableau commun ; des lettres se perdent, le
//! réseau se coupe des heures, Glucose se ferme et se rouvre. **Aucune lettre ne dit un mot d'un rideau personnel, et rien
//! de ce qui arrive n'en retire un.**

use super::retour_tests::{ferme, rentrer};
use super::tests::{depart, Salle};
use super::*;
use crate::curtain_model::CurtainOwner;
use crate::hasard::Hasard;
use crate::types::{Annotation, CanvasFolder};
use std::collections::BTreeSet;

/// **Un pas de la partie** : rien n'y dépend d'un pas voisin, on peut en retirer.
#[derive(Clone, Debug)]
struct Pas {
    qui: usize,
    choix: usize,
    lequel: usize,
    n: usize,
    poste: bool,
    /// Les lettres de ce départ qui n'arrivent pas : un bit chacune.
    perdues: usize,
    livre: [bool; 3],
}

/// **Qui est à table.**
#[derive(Clone, Copy, Debug)]
enum Table {
    Deux,
    /// Une troisième personne.
    Trois,
    /// Le second appareil d'Alice, qui signe comme elle.
    SesDeuxAppareils,
}

const TABLES: [Table; 3] = [Table::Deux, Table::Trois, Table::SesDeuxAppareils];

impl Table {
    fn combien(self) -> usize {
        match self {
            Self::Deux => 2,
            _ => 3,
        }
    }
}

fn tirer(h: &mut Hasard, n: usize, table: Table) -> Pas {
    Pas {
        qui: h.sous(table.combien()),
        choix: h.sous(17),
        lequel: h.sous(1000),
        n,
        poste: h.sous(3) == 0,
        perdues: if h.sous(3) == 0 { h.sous(8) } else { 0 },
        livre: std::array::from_fn(|_| h.sous(3) == 0),
    }
}

struct Joueur {
    s: Store,
    /// Le nom de cet appareil, dans ses mots.
    nom: &'static str,
    /// Le nom qu'il signe.
    signe: &'static str,
    /// Les tableaux de ses rideaux.
    rideaux: Vec<String>,
    vu: usize,
    dehors: bool,
    /// Les mots que sa main a mis dans son rideau, et n'a pas retirés : ce qui arrive n'en retire aucun.
    voulus: BTreeSet<String>,
}

impl Joueur {
    /// Les mots de ses rideaux personnels, et des dossiers qu'ils ouvrent.
    fn mots(&self) -> BTreeSet<String> {
        let siens = format!("secret-{}-", self.nom);
        let notes = self.s.project.boards.iter().flat_map(|b| &b.annotations);
        notes
            .map(|a| a.id().to_string())
            .filter(|id| id.starts_with(&siens))
            .collect()
    }

    /// Un de ses rideaux est là, mais plus rien ne dit qu'il est personnel : le prochain mot partirait.
    fn sans_porte(&self) -> Option<String> {
        let projet = &self.s.project;
        let personnels = crate::store::journal::reste_ici::tableaux_d_ici(projet, None);
        let la = |t: &String| projet.boards.iter().any(|b| b.id == *t);
        (self.rideaux.iter())
            .any(|t| la(t) && !personnels.contains(t))
            .then(|| format!("un rideau de {} n'a plus de porte", self.nom))
    }

    /// Un tableau à elle seule, ici : l'un de ses rideaux, ou un dossier qu'il ouvre.
    fn un_tableau_a_soi(&self, lequel: usize) -> Option<String> {
        let boards = &self.s.project.boards;
        let mut la: Vec<String> = crate::store::boards::atteints(boards, &self.rideaux)
            .into_iter()
            .filter(|t| boards.iter().any(|b| b.id == *t))
            .collect();
        la.sort();
        (!la.is_empty()).then(|| la[lequel % la.len()].clone())
    }

    /// Ce que fait sa main. Rend sa phrase.
    fn geste(&mut self, p: &Pas, commun: &str) -> String {
        let chez_soi = self.un_tableau_a_soi(p.lequel);
        let (s, n) = (&mut self.s, p.n);
        let b = s.project.boards.iter().find(|b| b.id == commun).unwrap();
        let notes: Vec<String> = b.annotations.iter().map(|a| a.id().to_string()).collect();
        let une = (!notes.is_empty()).then(|| notes[p.lequel % notes.len()].clone());
        let membrane = notes.iter().any(|id| id == "m");
        match (p.choix, une) {
            (0..=3, _) if chez_soi.is_some() => {
                let id = format!("secret-{}-{n}", self.nom);
                s.add_annotation(
                    &chez_soi.unwrap(),
                    Annotation::text(&id, n as f64, 0.0, &id),
                );
                format!("écrit {id}")
            }
            (4..=5, _) if membrane => {
                s.en_l_emportant(|s| s.remove_annotations(commun, &["m"]));
                "retire la membrane".into()
            }
            (6..=7, _) => format!("Ctrl+Z : {}", s.undo()),
            (8, _) => format!("Ctrl+Y : {}", s.redo()),
            (9..=10, _) => {
                let id = format!("commun-{}-{n}", self.nom);
                s.add_annotation(commun, Annotation::text(&id, n as f64, 0.0, &id));
                format!("écrit {id}")
            }
            (11, Some(id)) => {
                s.set_selected_annotation_ids(vec![id.clone()]);
                s.move_selected(commun, 10.0, 5.0);
                format!("glisse {id}")
            }
            (14, _) if membrane => {
                let neuf = s.creer_un_rideau("m", soi(self.signe), 1).unwrap();
                self.rideaux.push(neuf.clone());
                format!("ouvre un rideau de plus, {neuf}")
            }
            (15, _) if chez_soi.is_some() => {
                let dossier = format!("secret-dossier-{n}");
                let ou = chez_soi.unwrap();
                // Il avale les mots qu'il couvre.
                s.create_folder(&ou, CanvasFolder::new(&dossier, &dossier, ""));
                format!("pose {dossier}")
            }
            _ => "ne fait rien".into(),
        }
    }

    /// Ses lettres partent ; celles que `perdues` désigne n'arrivent pas. Rend celle qui dit un secret.
    fn poster(&mut self, salle: &mut Salle, perdues: usize) -> Option<String> {
        self.s.partager_les_gestes();
        let mut fuite = None;
        for (i, lettre) in self.s.prendre_les_sortants().into_iter().enumerate() {
            let dit = format!("{lettre:?}");
            if dit.contains("secret-") {
                fuite = Some(dit);
            }
            if i > 2 || perdues & (1 << i) == 0 {
                salle.lettres.push((salle.lettres.len() as u64 + 1, lettre));
            }
        }
        fuite
    }

    /// Reçoit la salle, ou ferme Glucose, ou le rouvre : rien de cela ne retire un mot de son rideau.
    fn sans_perdre(&mut self, quoi: &str, faire: impl FnOnce(&mut Self)) -> Option<String> {
        faire(self);
        let perdus: Vec<String> = self.voulus.difference(&self.mots()).cloned().collect();
        (!perdus.is_empty()).then(|| format!("{quoi} retire {perdus:?} à {}", self.nom))
    }
}

fn soi(nom: &str) -> CurtainOwner {
    CurtainOwner {
        id: nom.into(),
        name: nom.into(),
        color: "#ff0000".into(),
    }
}

/// Chacun a son rideau personnel dans la membrane « m ».
fn asseoir(table: Table) -> (Salle, Vec<Joueur>, String) {
    let (mut salle, mut alice, mut bob) = depart();
    let commun = alice.project.boards[0].id.clone();
    alice.add_annotation(&commun, Annotation::membrane("m", 0.0, 0.0, 400.0, 300.0));
    salle.poster(&mut alice);
    salle.livrer(&mut alice);
    salle.livrer(&mut bob);
    let mut tous = vec![(alice, "Alice", "Alice"), (bob, "Bob", "Bob")];
    match table {
        Table::Deux => {}
        Table::Trois => tous.push((salle.rejoindre("r1", true), "Rose", "Rose")),
        Table::SesDeuxAppareils => tous.push((salle.rejoindre("m1", true), "Mobile", "Alice")),
    }
    let vu = salle.lettres.len();
    let joueurs = tous.into_iter().map(|(mut s, nom, signe)| {
        s.proprietaire = Some(signe.into());
        let rideau = s.creer_un_rideau("m", soi(signe), 1).unwrap();
        Joueur {
            s,
            nom,
            signe,
            rideaux: vec![rideau],
            vu,
            dehors: false,
            voulus: BTreeSet::new(),
        }
    });
    (salle, joueurs.collect(), commun)
}

/// Joue ces pas, puis tout le monde revient et reçoit : la phrase de ce qui ne va pas, ou `None`.
fn jouer(pas: &[Pas], table: Table) -> Option<String> {
    let (mut salle, mut tous, commun) = asseoir(table);
    let combien = tous.len();
    let mut jeu = Vec::new();
    let fin = pas.len();
    // Trois tours de plus, sans un geste ni une perte : chacun rentre, poste et reçoit.
    let calme = (0..3 * combien).map(|i| Pas {
        qui: i % combien,
        choix: if i < combien { 13 } else { 99 },
        lequel: 0,
        n: fin + i,
        poste: true,
        perdues: 0,
        livre: [true; 3],
    });
    for (i, p) in pas.iter().cloned().chain(calme).enumerate() {
        let j = &mut tous[p.qui];
        let mut chute = None;
        let phrase = match p.choix {
            12 | 13 if i < fin || j.dehors => {
                let marque = format!("{}{}", ["a", "k", "r"][p.qui], p.n);
                j.dehors = !j.dehors;
                let (dehors, vu) = (j.dehors, j.vu);
                chute = j.sans_perdre("fermer ou rouvrir", |j| match dehors {
                    true => {
                        j.s = ferme(&j.s);
                        // Une version d'avant ne donne pas de marque à ce qui naît loin de la salle.
                        let marque = format!("{}h{}", ["a", "k", "r"][p.qui], p.n);
                        assert!(p.lequel % 2 == 0 || j.s.participer(&marque));
                    }
                    false => {
                        rentrer(&salle, &mut j.s, vu, &marque);
                        j.vu = salle.lettres.len();
                    }
                });
                ["rouvre Glucose", "ferme Glucose"][usize::from(dehors)].to_string()
            }
            _ => {
                let avant = j.mots();
                let phrase = j.geste(&p, &commun);
                let apres = j.mots();
                j.voulus.retain(|mot| apres.contains(mot));
                j.voulus.extend(apres.difference(&avant).cloned());
                phrase
            }
        };
        jeu.push(format!("{} {phrase}", j.nom));
        if p.poste && !j.dehors {
            let fuite = j.poster(&mut salle, p.perdues);
            chute = chute.or(fuite.map(|l| format!("une lettre dit un secret : {l}")));
            jeu.push(format!("  part, perdues {:03b}", p.perdues));
        }
        for (j, _) in tous
            .iter_mut()
            .zip(p.livre)
            .filter(|(j, l)| *l && !j.dehors)
        {
            jeu.push(format!("  {} reçoit", j.nom));
            let recu = j.sans_perdre("recevoir", |j| {
                salle.livrer(&mut j.s);
            });
            j.vu = salle.lettres.len();
            chute = chute.or(recu);
        }
        let chute = chute.or_else(|| tous.iter().find_map(Joueur::sans_porte));
        if let Some(chute) = chute {
            return Some(format!("{chute}\n  {}", jeu.join("\n  ")));
        }
    }
    None
}

/// Une partie de vingt-cinq pas ; la chute, réduite aux pas qui comptent.
fn partie(graine: u64, table: Table) -> Option<String> {
    let mut h = Hasard::de(graine);
    let mut pas: Vec<Pas> = (0..25).map(|n| tirer(&mut h, n, table)).collect();
    jouer(&pas, table)?;
    let mut i = 0;
    while i < pas.len() {
        let mut moins = pas.clone();
        moins.remove(i);
        if jouer(&moins, table).is_some() {
            (pas, i) = (moins, 0);
        } else {
            i += 1;
        }
    }
    Some(format!(
        "graine {graine}, {table:?} : {}",
        jouer(&pas, table)?
    ))
}

#[test]
fn rideau_261_singe_aucune_lettre_ne_dit_un_rideau_personnel() {
    for graine in 0..3000 {
        if let Some(chute) = TABLES.iter().find_map(|t| partie(graine, *t)) {
            panic!("{chute}");
        }
    }
}

/// **Bien plus de parties**, une part par cœur : `GRAINES=0..120000 cargo test … singe_secret_long -- --ignored`.
#[test]
#[ignore = "avec les singes de la nuit : une demi-minute, tous les cœurs"]
fn rideau_261_singe_secret_long() {
    let bornes = std::env::var("GRAINES").unwrap_or_else(|_| "0..120000".into());
    let (de, a) = bornes.split_once("..").expect("GRAINES=de..a");
    let (de, a): (u64, u64) = (de.parse().unwrap(), a.parse().unwrap());
    let coeurs = std::thread::available_parallelism().map_or(4, |n| n.get() as u64);
    let chutes: Vec<String> = std::thread::scope(|s| {
        let parts: Vec<_> = (0..coeurs)
            .map(|k| {
                s.spawn(move || {
                    (de + k..a)
                        .step_by(coeurs as usize)
                        .flat_map(|g| TABLES.iter().filter_map(move |t| partie(g, *t)))
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        (parts.into_iter())
            .flat_map(|p| p.join().unwrap())
            .collect()
    });
    // Les plus courtes d'abord.
    let mut vues = chutes.clone();
    vues.sort_by_key(|c| c.lines().count());
    vues.truncate(6);
    let vues = vues.join("\n\n");
    assert!(chutes.is_empty(), "{} chute(s)\n{vues}", chutes.len());
}
