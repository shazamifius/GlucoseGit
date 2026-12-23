//! **Le singe du secret** : Alice et Bob ont chacun un rideau personnel dans la même membrane. Ils y écrivent, retirent la
//! membrane, la rendent, écrivent au tableau commun ; des lettres se perdent, le réseau se coupe des heures, Glucose se
//! ferme et se rouvre. **Aucune lettre ne dit un mot d'un rideau personnel, et rien de ce qui arrive n'en retire un.**

use super::retour_tests::{ferme, rentrer};
use super::tests::{depart, Salle};
use super::*;
use crate::curtain_model::CurtainOwner;
use crate::hasard::Hasard;
use crate::types::Annotation;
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
    livre: [bool; 2],
}

fn tirer(h: &mut Hasard, n: usize) -> Pas {
    Pas {
        qui: h.sous(2),
        choix: h.sous(14),
        lequel: h.sous(1000),
        n,
        poste: h.sous(3) == 0,
        perdues: if h.sous(3) == 0 { h.sous(8) } else { 0 },
        livre: [h.sous(3) == 0, h.sous(3) == 0],
    }
}

struct Joueur {
    s: Store,
    nom: &'static str,
    rideau: String,
    vu: usize,
    dehors: bool,
    /// Les mots que sa main a mis dans son rideau, et n'a pas retirés : ce qui arrive n'en retire aucun.
    voulus: BTreeSet<String>,
}

impl Joueur {
    /// Les mots de son rideau personnel, où qu'il soit.
    fn mots(&self) -> BTreeSet<String> {
        let b = self.s.project.boards.iter().find(|b| b.id == self.rideau);
        let notes = b.into_iter().flat_map(|b| &b.annotations);
        notes.map(|a| a.id().to_string()).collect()
    }

    /// Son rideau est là, mais plus rien ne dit qu'il est personnel : le prochain mot partirait.
    fn sans_porte(&self) -> Option<String> {
        let la = self.s.project.boards.iter().any(|b| b.id == self.rideau);
        let porte = self.s.membrane_du_rideau(&self.rideau).is_some();
        (la && !porte).then(|| format!("le rideau de {} n'a plus de porte", self.nom))
    }

    /// Ce que fait sa main. Rend sa phrase.
    fn geste(&mut self, p: &Pas, commun: &str) -> String {
        let (s, n) = (&mut self.s, p.n);
        let b = s.project.boards.iter().find(|b| b.id == commun).unwrap();
        let notes: Vec<String> = b.annotations.iter().map(|a| a.id().to_string()).collect();
        let une = (!notes.is_empty()).then(|| notes[p.lequel % notes.len()].clone());
        let chez_soi = s.project.boards.iter().any(|b| b.id == self.rideau);
        match (p.choix, une) {
            (0..=3, _) if chez_soi => {
                let id = format!("secret-{}-{n}", self.nom);
                s.add_annotation(&self.rideau, Annotation::text(&id, n as f64, 0.0, &id));
                format!("écrit {id}")
            }
            (4..=5, _) if notes.iter().any(|id| id == "m") => {
                s.remove_annotations(commun, &["m"]);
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

/// Deux joueurs, chacun son rideau personnel dans la membrane « m ».
fn table() -> (Salle, [Joueur; 2], String) {
    let (mut salle, mut alice, mut bob) = depart();
    let commun = alice.project.boards[0].id.clone();
    alice.add_annotation(&commun, Annotation::membrane("m", 0.0, 0.0, 400.0, 300.0));
    salle.poster(&mut alice);
    salle.livrer(&mut alice);
    salle.livrer(&mut bob);
    let vu = salle.lettres.len();
    let joueurs = [(alice, "Alice"), (bob, "Bob")].map(|(mut s, nom)| {
        s.proprietaire = Some(nom.into());
        let soi = CurtainOwner {
            id: nom.into(),
            name: nom.into(),
            color: "#ff0000".into(),
        };
        let rideau = s.creer_un_rideau("m", soi, 1).unwrap();
        Joueur {
            s,
            nom,
            rideau,
            vu,
            dehors: false,
            voulus: BTreeSet::new(),
        }
    });
    (salle, joueurs, commun)
}

/// Joue ces pas, puis tout le monde revient et reçoit : la phrase de ce qui ne va pas, ou `None`.
fn jouer(pas: &[Pas]) -> Option<String> {
    let (mut salle, mut tous, commun) = table();
    let mut jeu = Vec::new();
    let fin = pas.len();
    // Trois tours de plus, sans un geste ni une perte : chacun rentre, poste et reçoit.
    let calme = (0..6).map(|i| Pas {
        qui: i % 2,
        choix: if i < 2 { 13 } else { 99 },
        lequel: 0,
        n: fin + i,
        poste: true,
        perdues: 0,
        livre: [true, true],
    });
    for (i, p) in pas.iter().cloned().chain(calme).enumerate() {
        let j = &mut tous[p.qui];
        let mut chute = None;
        let phrase = match p.choix {
            12 | 13 if i < fin || j.dehors => {
                let marque = format!("{}{}", ["a", "k"][p.qui], p.n);
                j.dehors = !j.dehors;
                let (dehors, vu) = (j.dehors, j.vu);
                chute = j.sans_perdre("fermer ou rouvrir", |j| match dehors {
                    true => j.s = ferme(&j.s),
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
fn partie(graine: u64) -> Option<String> {
    let mut h = Hasard::de(graine);
    let mut pas: Vec<Pas> = (0..25).map(|n| tirer(&mut h, n)).collect();
    jouer(&pas)?;
    let mut i = 0;
    while i < pas.len() {
        let mut moins = pas.clone();
        moins.remove(i);
        if jouer(&moins).is_some() {
            (pas, i) = (moins, 0);
        } else {
            i += 1;
        }
    }
    Some(format!("graine {graine} : {}", jouer(&pas)?))
}

#[test]
fn rideau_261_singe_aucune_lettre_ne_dit_un_rideau_personnel() {
    for graine in 0..3000 {
        if let Some(chute) = partie(graine) {
            panic!("{chute}");
        }
    }
}

/// **Bien plus de parties**, une part par cœur : `GRAINES=0..120000 cargo test … singe_secret_long -- --ignored`.
#[test]
#[ignore = "à la main : une à deux minutes"]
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
                        .filter_map(partie)
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        (parts.into_iter())
            .flat_map(|p| p.join().unwrap())
            .collect()
    });
    let vues = chutes
        .iter()
        .take(6)
        .cloned()
        .collect::<Vec<_>>()
        .join("\n\n");
    assert!(chutes.is_empty(), "{} chute(s)\n{vues}", chutes.len());
}
