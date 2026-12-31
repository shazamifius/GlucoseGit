//! **Le singe du rideau** (PARTAGE-4) : Alice sur deux appareils, et Bob, ouvrent leurs rideaux, les reprennent, y écrivent, se
//! risquent dans ceux des autres, au hasard ; la salle livre quand elle veut. Chacun perd aussi le réseau, ferme Glucose, écrit
//! sans la salle et revient, retire une membrane, remonte le temps. **À tout instant** : aucun nom d'ici et aucun mot écrit dans un
//! rideau fermé ne part ; un rideau fermé a sa porte ; celui d'un autre appareil ne bouge pas sous la main. **À la fin** : tous
//! voient les mêmes rideaux ouverts, et rien de ce que quelqu'un a écrit chez lui n'a disparu.

use super::partager_tests::ouvrir;
use super::retour_tests::ecart::refuser;
use super::retour_tests::{ferme, rentrer};
use super::tests::{depart, se_lit_entiere, Salle};
use super::*;
use crate::curtain_model::CurtainOwner;
use crate::hasard::Hasard;
use crate::store::importer::Reponses;
use crate::store::journal::Transaction;
use crate::store::lot::Provenance;
use crate::store::noms_de_tableaux::{est_d_ici, ouvert_par, racine, rideau_dit, rideaux_dits};
use crate::store::Ouverture;
use crate::types::{Annotation, CanvasFolder, Project};
use std::collections::BTreeMap;

/// **Un pas de la partie** : rien n'y dépend d'un pas voisin, on peut en retirer.
#[derive(Clone, Debug)]
struct Pas {
    /// Son rang : Alice, Bob, le second appareil d'Alice.
    qui: usize,
    choix: usize,
    lequel: usize,
    n: usize,
    poste: bool,
    livre: [bool; 3],
    /// Le rideau, ou la membrane, où il se fait.
    ou: usize,
    /// Les lettres de ce départ que le réseau perd : un bit chacune.
    perdues: usize,
}

/// **Ce que la partie permet.**
#[derive(Clone, Copy, Debug)]
struct Regle {
    joueurs: usize,
    /// On retire des mots, on défait, on remonte le temps : un mot peut alors manquer.
    defaire: bool,
    /// Le réseau perd des lettres : on ne demande plus que tous finissent pareils.
    perdre: bool,
    /// Plutôt que de couper le réseau, la salle se met à refuser ce qu'il écrit : ses gestes en route se défont chez lui seul.
    refuser: bool,
    /// On rend un seul nœud à un moment d'avant.
    rendre: bool,
    /// On copie, on coupe, on colle, d'un rideau au tableau de tous et retour.
    coller: bool,
}

const NOMS: [&str; 3] = ["Alice", "Bob", "Alice (mobile)"];
const MARQUES: [&str; 3] = ["a", "k", "m"];
const MEMBRANES: [&str; 2] = ["membrane-1", "membrane-2"];

fn tirer(h: &mut Hasard, n: usize, r: Regle) -> Pas {
    Pas {
        qui: h.sous(r.joueurs),
        choix: h.sous(20),
        lequel: h.sous(1000),
        n,
        poste: h.sous(3) > 0,
        livre: std::array::from_fn(|_| h.sous(3) == 0),
        ou: h.sous(1000),
        perdues: if r.perdre && h.sous(2) == 0 {
            h.sous(8)
        } else {
            0
        },
    }
}

fn a_l_appareil(s: &Store, rideau: &str) -> bool {
    est_d_ici(rideau) || ouvert_par(rideau, &s.appareil)
}

/// Les rideaux de ce document, les siens ou ceux qu'un autre appareil lui montre.
fn rideaux(s: &Store, siens: bool) -> Vec<String> {
    let tous = rideaux_dits(&s.project).map(str::to_string);
    tous.filter(|r| a_l_appareil(s, r) == siens).collect()
}

/// Les textes d'un tableau : leur nom, tout ce qu'ils portent. L'ordre de deux nœuds posés en même temps n'est pas comparé.
fn textes(s: &Store, tableau: &str) -> BTreeMap<String, String> {
    let b = s.project.boards.iter().find(|b| b.id == tableau);
    let notes = b.into_iter().flat_map(|b| b.annotations.iter().cloned());
    // Les rideaux d'une membrane se comparent à part : un personnel n'est que chez son propriétaire.
    let notes = notes.map(|mut a| {
        if let Annotation::Membrane { curtains, .. } = &mut a {
            curtains.clear();
        }
        (a.id().to_string(), format!("{a:?}"))
    });
    notes.collect()
}

/// Ce que chaque rideau ouvert contient, et les fiches que montrent les membranes.
fn montres(s: &Store) -> (BTreeMap<String, BTreeMap<String, String>>, Vec<String>) {
    let tableaux = s.project.boards.iter().map(|b| b.id.clone());
    let ouverts = tableaux.filter(|id| rideau_dit(id).is_some_and(|r| !est_d_ici(r)));
    let notes = s.project.boards.iter().flat_map(|b| &b.annotations);
    let mut fiches: Vec<String> = notes
        .filter_map(|a| match a {
            Annotation::Membrane { curtains, .. } => Some((a.id(), curtains)),
            _ => None,
        })
        .flat_map(|(m, curtains)| curtains.iter().map(move |c| (m, c)))
        .filter(|(_, c)| !c.board_id.as_deref().is_some_and(est_d_ici))
        .map(|(m, c)| format!("{m} {c:?}"))
        .collect();
    fiches.sort();
    (
        ouverts.map(|t| (t.clone(), textes(s, &t))).collect(),
        fiches,
    )
}

/// Ce mot est-il quelque part dans ce document ?
fn a_le_mot(s: &Store, mot: &str) -> bool {
    s.project.boards.iter().any(|b| b.annotation(mot).is_some())
}

/// Une lettre porte-t-elle ce mot, ou un nom d'ici ?
fn fuite(lettre: &Sortant, seule: &[String]) -> Option<String> {
    let dite = format!("{lettre:?}");
    if dite.contains("ici-") {
        return Some("un nom d'ici".into());
    }
    let dit = |mot: &&String| dite.contains(&format!("\"{mot}\""));
    seule.iter().find(dit).cloned()
}

/// **L'un des trois** : son document, ce qu'il a déjà reçu de la salle, et s'il en est sorti.
struct Joueur {
    s: Store,
    vu: usize,
    dehors: bool,
    /// Il a reçu depuis son dernier envoi : le réseau est là, et ce qu'il a écrit part avant qu'il ne ferme. Fermer dans la
    /// seconde où l'on retrouve le réseau laisse ces mots dans la Time Machine seule (fiche 521 § 5).
    en_ligne: bool,
    /// Le réseau est coupé, Glucose toujours ouvert.
    coupe: bool,
    /// Ce qu'il a écrit dans ses rideaux.
    ecrits: Vec<String>,
    /// Ce qu'il a écrit dans un rideau fermé, et que rien n'a ouvert depuis : personne ne le reçoit.
    seule: Vec<String>,
    /// Un nœud revenu porte un nom neuf : ce nom, et le mot qu'il dit.
    revenus: BTreeMap<String, String>,
    /// Son presse-papiers.
    lot: Option<Project>,
    /// Le document à des moments d'avant : la Time Machine.
    passes: Vec<Project>,
}

impl Joueur {
    fn nouveau(s: Store, vu: usize) -> Self {
        Self {
            passes: vec![s.project.clone()],
            s,
            vu,
            dehors: false,
            en_ligne: false,
            coupe: false,
            ecrits: Vec::new(),
            seule: Vec::new(),
            revenus: BTreeMap::new(),
            lot: None,
        }
    }

    /// La salle n'a pas encore rendu une de ses lettres.
    fn attend(&self) -> bool {
        (self.s.partage.as_ref()).is_some_and(|p| p.en_attente() > 0)
    }

    /// Ses lettres partent ; `perdues` n'arrivent pas. Rend ce qu'une d'elles n'aurait pas dû dire, arrivée ou non.
    fn poster(&mut self, salle: &mut Salle, perdues: usize) -> Option<String> {
        if self.dehors || self.coupe {
            return None;
        }
        self.en_ligne = false;
        self.s.partager_les_gestes();
        let mut trop_dit = None;
        for (i, lettre) in self.s.prendre_les_sortants().into_iter().enumerate() {
            se_lit_entiere(&self.s, &lettre);
            trop_dit = trop_dit.or(fuite(&lettre, &self.seule));
            if i > 2 || perdues & (1 << i) == 0 {
                salle.lettres.push((salle.lettres.len() as u64 + 1, lettre));
            }
        }
        trop_dit
    }

    fn recevoir(&mut self, salle: &Salle) {
        if !self.dehors && !self.coupe {
            salle.livrer(&mut self.s);
            self.vu = salle.lettres.len();
            self.en_ligne = true;
        }
    }

    /// Ferme Glucose — ce qui n'était pas parti n'est plus que dans son fichier —, ou le rouvre dans la salle.
    /// `retenue` : combien de numéros une lettre refusée retient sous ce que le fichier contient vraiment.
    fn sortir_ou_rentrer(
        &mut self,
        salle: &mut Salle,
        marque: &str,
        retenue: usize,
    ) -> (String, Option<String>) {
        let trop_dit = match self.en_ligne {
            true => self.poster(salle, 0),
            false => None,
        };
        self.dehors = !self.dehors;
        if self.dehors {
            self.s = ferme(&self.s);
            return ("ferme Glucose".into(), trop_dit);
        }
        let borne = self.vu.saturating_sub(retenue).max(1);
        let rencontres = rentrer(salle, &mut self.s, borne, marque);
        (self.vu, self.coupe) = (salle.lettres.len(), false);
        let phrase = format!("rouvre Glucose, borne {borne} : {rencontres:?}");
        (phrase, trop_dit)
    }

    fn couper(&mut self, coupe: bool) {
        self.coupe = coupe;
        self.s.relier_a_la_salle(!coupe);
    }

    /// Les membranes des tableaux à tous, et le leur.
    fn membranes(&self) -> Vec<(String, String)> {
        let a_tous = self
            .s
            .project
            .boards
            .iter()
            .filter(|b| rideau_dit(&b.id).is_none());
        let la = a_tous.flat_map(|b| b.annotations.iter().map(move |a| (b, a)));
        la.filter(|(_, a)| matches!(a, Annotation::Membrane { .. }))
            .map(|(b, a)| (b.id.clone(), a.id().to_string()))
            .collect()
    }

    /// Un onglet neuf, avec sa membrane.
    fn onglet(&mut self, n: usize) -> String {
        let nom = self.s.add_board("Neuf");
        let membrane = format!("membrane-{nom}-{n}");
        let elle = Annotation::membrane(&membrane, 0.0, 0.0, 300.0, 300.0);
        self.s.add_annotation(&nom, elle);
        format!("un onglet {nom}")
    }

    /// **La salle refuse ce qu'il écrit** : ce qu'elle a numéroté est arrivé avant, le reste n'aura pas de numéro. Ce qu'il a écrit dans un rideau fermé n'y
    /// était pas, et reste.
    fn refuser(&mut self, salle: &Salle) -> String {
        let la = |j: &Self| {
            let siens = j.seule.iter().filter(|mot| a_le_mot(&j.s, mot));
            siens.cloned().collect::<Vec<_>>()
        };
        let avant = la(self);
        self.s.partager_les_gestes();
        self.s.prendre_les_sortants();
        salle.mettre_en_file(&mut self.s, &[]);
        self.vu = salle.lettres.len();
        refuser(salle, &mut self.s);
        assert_eq!(la(self), avant, "le refus emporte un mot d'un rideau fermé");
        let s = &self.s;
        self.ecrits.retain(|mot| a_le_mot(s, mot));
        // Ce que l'écran dit ouvert l'est dans la salle, et rien d'autre ne l'est.
        let ouverts = |s: &Store| montres(s).0.into_keys().collect::<Vec<_>>();
        let la_bas = ouverts(&salle.rejoindre("t1", false));
        assert_eq!(ouverts(s), la_bas, "l'écran et la salle, au refus");
        "ne peut plus écrire".into()
    }

    /// Un de ses rideaux est là deux fois, sous deux noms.
    fn en_double(&self) -> Option<String> {
        let siens = rideaux(&self.s, true);
        let deux = |t: &&String| siens.iter().filter(|r| racine(r) == racine(t)).count() > 1;
        siens.iter().find(deux).cloned()
    }

    /// Un de ses rideaux est là, et plus aucune membrane ne l'ouvre.
    fn sans_porte(&self) -> Option<String> {
        let mut siens = rideaux(&self.s, true).into_iter();
        siens.find(|t| self.s.membrane_du_rideau(t).is_none())
    }

    /// Crée un rideau dans cette membrane, si elle est là.
    fn creer(&mut self, membrane: &str) -> bool {
        let nom = self.s.proprietaire.clone().unwrap();
        let porteur = self.s.project.boards.iter();
        let mut porteur = porteur.filter(|b| b.annotation(membrane).is_some());
        let ouvert = porteur.any(|b| rideau_dit(&b.id).is_some_and(|r| !est_d_ici(r)));
        let elle = CurtainOwner {
            id: nom.clone(),
            name: nom,
            color: "#ff0000".into(),
        };
        let cree = self.s.creer_un_rideau(membrane, elle, 1).is_ok();
        if cree && std::env::var("SONDE").is_ok() {
            let t = rideaux(&self.s, true).into_iter().next_back().unwrap();
            let t = self
                .s
                .project
                .boards
                .iter()
                .rev()
                .find(|b| b.id.starts_with("ici"))
                .map_or(t, |b| b.id.clone());
            let mot = format!("dedans-{}", t.trim_start_matches("ici-"));
            self.s
                .add_annotation(&t, Annotation::text(&mot, 0.0, 0.0, &mot));
        }
        assert!(!(cree && ouvert), "un rideau dans un rideau ouvert");
        cree
    }

    /// Retire cette membrane : ce que portaient ses rideaux s'en va avec eux, de sa main.
    fn retirer(&mut self, (tableau, membrane): (&str, &str)) -> bool {
        (self.s).en_l_emportant(|s| s.remove_annotations(tableau, &[membrane]));
        let retiree = !a_le_mot(&self.s, membrane);
        let s = &self.s;
        self.ecrits.retain(|mot| !retiree || a_le_mot(s, mot));
        retiree
    }

    /// **Le pas `p`, hors du réseau.** Rend sa phrase.
    fn geste(&mut self, p: &Pas, r: Regle) -> String {
        let siens = rideaux(&self.s, true);
        let tous = [siens.clone(), rideaux(&self.s, false)].concat();
        let parmi = |noms: &[String]| noms.get(p.ou % noms.len().max(1)).cloned();
        let la = self.membranes();
        let Some((tableau, membrane)) = la.get(p.lequel / 4 % la.len().max(1)) else {
            return "n'a plus de membrane".into();
        };
        match p.choix {
            0..=2 => {
                let Some(t) = parmi(&siens) else {
                    return "n'a pas de rideau".into();
                };
                let vers = match est_d_ici(&t) {
                    true => Ouverture::Montre,
                    false => Ouverture::MoiSeul,
                };
                format!("{t} : {vers:?}, {}", ouvrir(&mut self.s, &t, vers))
            }
            3..=5 => self.ecrire(p, parmi(&tous)),
            6 => self.toucher(p, parmi(&tous), false),
            7 if r.defaire => self.toucher(p, parmi(&tous), true),
            7 if r.rendre => self.retirer_un_mot(p, parmi(&siens)),
            8 if r.defaire => format!("Ctrl+Z : {}", self.s.undo()),
            9 if r.defaire => format!("Ctrl+Y : {}", self.s.redo()),
            10 => {
                self.s.set_selected_annotation_ids(vec![membrane.clone()]);
                self.s.move_selected(tableau, 7.0, 3.0);
                format!("glisse {membrane}")
            }
            11 if p.lequel.is_multiple_of(3) => {
                format!("retire {membrane} : {}", self.retirer((tableau, membrane)))
            }
            11 | 14 if r.coller => {
                let ou = [vec![tableau.clone()], tous.clone()].concat();
                self.copier(p, &ou[p.ou % ou.len()])
            }
            16 if r.coller && !p.lequel.is_multiple_of(4) => {
                let ou = [vec![tableau.clone()], tous.clone()].concat();
                self.coller(p, &ou[p.ou % ou.len()])
            }
            12 => format!("un rideau dans {membrane} : {}", self.creer(membrane)),
            13 if r.defaire => {
                let i = p.lequel % self.passes.len();
                let passe = self.passes[i].clone();
                if passe != self.s.project {
                    remonter(&mut self.s, &passe);
                }
                format!("remonte au moment {i}")
            }
            8 | 9 | 13 if r.rendre => self.rendre(p),
            15 => {
                let titre = format!("titre-{}{}", MARQUES[p.qui], p.n);
                self.s.update_annotation(tableau, membrane, |a| {
                    if let Annotation::Membrane { text, .. } = a {
                        *text = Some(titre.clone());
                    }
                });
                format!("titre {membrane} : {titre}")
            }
            16 if p.lequel.is_multiple_of(4) => self.onglet(p.n),
            17 if !self.dehors => {
                self.couper(!self.coupe);
                format!("réseau coupé : {}", self.coupe)
            }
            18 => self.dossier(p, parmi(&siens)),
            19 => self.dedans(p, parmi(&siens)),
            _ => "ne fait rien".to_string(),
        }
    }

    /// **Rend un seul nœud** tel qu'à un moment d'avant. Ce que le bouton dit que tous liront peut partir ; rien d'autre.
    fn rendre(&mut self, p: &Pas) -> String {
        let i = p.lequel % self.passes.len();
        let passe = self.passes[i].clone();
        let notes = passe.boards.iter().flat_map(|b| &b.annotations);
        let noms: Vec<&str> = notes.map(Annotation::id).collect();
        let Some(id) = noms.get(p.ou % noms.len().max(1)) else {
            return "n'a rien à rendre".into();
        };
        let alors = crate::store::Alors {
            projet: &passe,
            histoire: &[],
            rang: 0,
            salle: true,
        };
        let dit = self.s.ce_que_rendrait(alors, id);
        let fait = self.s.rendre_un_noeud(alors, id);
        let mot = self
            .revenus
            .get(*id)
            .map_or(*id, String::as_str)
            .to_string();
        if dit.is_ok_and(|rendu| rendu.pour_tous) {
            self.seule.retain(|m| *m != mot);
        }
        // Revenu dans un rideau fermé, il en partira quand on l'ouvrira. Revenu ailleurs, son nom n'excuse rien.
        if let Some((_, nom)) = fait.as_ref().filter(|(t, _)| est_d_ici(t)) {
            self.revenus.insert(nom.clone(), mot);
        }
        format!("rend {id} du moment {i} : {dit:?}, {fait:?}")
    }

    /// Copie un nœud de ce tableau, membranes comprises ; une fois sur trois, un de ses mots se coupe.
    fn copier(&mut self, p: &Pas, t: &str) -> String {
        let la: Vec<String> = textes(&self.s, t).into_keys().collect();
        let Some(id) = la.get(p.lequel % la.len().max(1)) else {
            return format!("n'a rien à copier dans {t}");
        };
        self.s.clear_selection();
        self.s.set_selected_annotation_ids(vec![id.clone()]);
        self.lot = self.s.extraire_la_selection(t);
        let coupe = p.n.is_multiple_of(3) && id.starts_with("mot-");
        if coupe && (self.ecrits.contains(id) || self.revenus.contains_key(id)) {
            self.s.delete_selected(t);
            let s = &self.s;
            self.ecrits.retain(|mot| a_le_mot(s, mot));
        }
        format!("copie {id} de {t}, coupe : {coupe}")
    }

    /// Colle. **Sur un tableau que d'autres lisent, c'est son choix** : ces mots-là ne sont plus à lui seul. Dans un rideau fermé,
    /// rien n'en part avant qu'il l'ouvre.
    fn coller(&mut self, p: &Pas, t: &str) -> String {
        let Some(lot) = self.lot.clone() else {
            return "n'a rien à coller".into();
        };
        let dits: Vec<String> = (lot.boards.iter().flat_map(|b| &b.annotations))
            .filter_map(Annotation::own_text)
            .collect();
        let d_ou = match p.n.is_multiple_of(2) {
            true => Provenance::CeDocument,
            false => Provenance::Ailleurs,
        };
        let centre = (p.n as f64 * 40.0, 100.0);
        let poses = self
            .s
            .coller_un_lot(t, lot, centre, d_ou, &Reponses::default());
        let poses = poses.expect("aucun domaine");
        for id in &poses {
            let b = self.s.project.boards.iter().find(|b| b.id == t);
            let texte = b.and_then(|b| b.annotation(id)?.own_text());
            self.revenus.extend(texte.map(|mot| (id.clone(), mot)));
        }
        if !est_d_ici(t) {
            self.seule.retain(|mot| !dits.contains(mot));
        }
        format!("colle {dits:?} dans {t}, {d_ou:?} : {poses:?}")
    }

    fn ecrire(&mut self, p: &Pas, ou: Option<String>) -> String {
        let Some(t) = ou else {
            return "n'a rien où écrire".into();
        };
        let id = format!("mot-{}{}", MARQUES[p.qui], p.n);
        self.s
            .add_annotation(&t, Annotation::text(&id, p.n as f64, 0.0, &id));
        if self.s.reprise_demandee(&t) {
            assert!(!a_le_mot(&self.s, &id), "un mot sous un nom qui se reprend");
            return format!("attend la reprise de {t}");
        }
        if self.s.lecteur() {
            assert!(!a_le_mot(&self.s, &id), "un lecteur a écrit");
            return format!("ne peut plus écrire dans {t}");
        }
        if a_l_appareil(&self.s, &t) {
            assert!(a_le_mot(&self.s, &id), "un mot refusé chez soi");
            self.ecrits.push(id.clone());
            if est_d_ici(&t) {
                self.seule.push(id.clone());
            }
        }
        format!("écrit {id} dans {t}")
    }

    /// Un dossier dans ce rideau, et un mot dedans.
    fn dossier(&mut self, p: &Pas, ou: Option<String>) -> String {
        let nom = format!("dossier-{}{}", MARQUES[p.qui], p.n);
        let mut elle = CanvasFolder::new(&nom, "Dossier", "");
        elle.x = 5000.0 + 1000.0 * p.n as f64;
        let Some(t) = ou else {
            return "n'a rien où poser un dossier".into();
        };
        self.s.create_folder(&t, elle);
        let b = self.s.project.boards.iter().find(|b| b.id == t);
        let ouvre = b.and_then(|b| b.folders.iter().find(|f| f.id == nom));
        let Some(dedans) = ouvre.map(|f| f.child_board_id.clone()) else {
            let refus = !est_d_ici(&t) || self.s.lecteur();
            assert!(refus, "un dossier refusé chez soi");
            return format!("aucun dossier dans {t}");
        };
        assert!(est_d_ici(&t), "un dossier dans un rideau ouvert");
        format!("un dossier : {}", self.ecrire(p, Some(dedans)))
    }

    /// Une membrane dans ce rideau, et un rideau à lui dedans.
    fn dedans(&mut self, p: &Pas, ou: Option<String>) -> String {
        let nom = format!("dedans-{}{}", MARQUES[p.qui], p.n);
        let Some(t) = ou else {
            return "n'a rien où poser une membrane".into();
        };
        let elle = Annotation::membrane(&nom, -5000.0, 1000.0 * p.n as f64, 300.0, 300.0);
        self.s.add_annotation(&t, elle);
        format!("dans {t}, un rideau dans {nom} : {}", self.creer(&nom))
    }

    /// Glisse un de ces textes, ou le retire.
    fn toucher(&mut self, p: &Pas, ou: Option<String>, retirer: bool) -> String {
        let t = ou.unwrap_or_default();
        let la: Vec<String> = textes(&self.s, &t).into_keys().collect();
        let Some(id) = la.get(p.lequel % la.len().max(1)) else {
            return "n'a rien à toucher".into();
        };
        if retirer {
            self.s.remove_annotations(&t, &[id.as_str()]);
        } else {
            self.s.set_selected_annotation_ids(vec![id.clone()]);
            self.s.move_selected(&t, 10.0, 5.0);
        }
        format!(
            "{} {id} dans {t}",
            ["glisse", "retire"][usize::from(retirer)]
        )
    }

    /// Retire un de ses mots, de sa main : il ne manquera à personne, et pourra revenir.
    fn retirer_un_mot(&mut self, p: &Pas, ou: Option<String>) -> String {
        let phrase = self.toucher(p, ou, true);
        let s = &self.s;
        self.ecrits.retain(|mot| a_le_mot(s, mot));
        phrase
    }

    /// Après son geste : un mot de ses rideaux ouverts n'est plus à lui seul. Rend ce qui a bougé chez un autre appareil.
    fn apres_son_geste(&mut self, avant: &[(String, BTreeMap<String, String>)]) -> Option<String> {
        // Ses dossiers compris : leurs tableaux portent le nom du rideau.
        let tableaux = self.s.project.boards.iter().map(|b| &b.id);
        for t in tableaux.filter(|t| rideau_dit(t).is_some_and(|r| !est_d_ici(r))) {
            let part = textes(&self.s, t);
            let dits: Vec<&String> = part
                .keys()
                .map(|n| self.revenus.get(n).unwrap_or(n))
                .collect();
            self.seule.retain(|mot| !dits.contains(&mot));
        }
        // Retirer sa membrane le peut, à un appareil du même propriétaire.
        let la = |t: &str| self.s.project.boards.iter().any(|b| b.id == t);
        let change = avant
            .iter()
            .find(|(t, m)| la(t) && textes(&self.s, t) != *m);
        change.map(|(t, _)| format!("{t}, d'un autre appareil, a bougé sous sa main"))
    }
}

/// La Time Machine, qui peut se refuser : la membrane d'alors emporterait le rideau d'un autre.
pub(super) fn remonter(s: &mut Store, passe: &Project) {
    let avant = s.project.clone();
    let edits =
        crate::store::journal::fusion_projet::fondre_le_document(&avant, passe, &avant).a_envoyer;
    let _ = s.appliquer_comme_un_geste(Transaction { edits });
}

/// Le début : deux membranes ; Alice a deux rideaux, chaque autre un.
fn debut(joueurs: usize) -> (Salle, Vec<Joueur>) {
    let (mut salle, mut alice, mut bob) = depart();
    (alice.proprietaire, bob.proprietaire) = (Some("Alice".into()), Some("Bob".into()));
    let main = alice.project.boards[0].id.clone();
    for (i, m) in MEMBRANES.into_iter().enumerate() {
        alice.add_annotation(
            &main,
            Annotation::membrane(m, 500.0 * i as f64, 0.0, 400.0, 300.0),
        );
    }
    // Les membranes sont connues de tous : nées loin de la salle, elles ont leur épreuve.
    salle.poster(&mut alice);
    salle.livrer(&mut alice);
    salle.livrer(&mut bob);
    let vu = salle.lettres.len();
    let mut tous = vec![Joueur::nouveau(alice, vu), Joueur::nouveau(bob, vu)];
    if joueurs > 2 {
        let mut mobile = salle.rejoindre("m0", true);
        mobile.proprietaire = Some("Alice".into());
        tous.push(Joueur::nouveau(mobile, vu));
    }
    for (i, j) in tous.iter_mut().enumerate() {
        assert!(j.creer(MEMBRANES[i % 2]));
    }
    assert!(tous[0].creer(MEMBRANES[1]));
    (salle, tous)
}

/// Joue ces pas ; une garde qui tombe en chemin est une chute comme une autre, qui se réduit aussi.
fn jouer(pas: &[Pas], r: Regle) -> Option<String> {
    let mut jeu = Vec::new();
    let joue = std::panic::AssertUnwindSafe(|| derouler(pas, r, &mut jeu));
    std::panic::catch_unwind(joue).unwrap_or_else(|garde| {
        let dit = (garde.downcast_ref::<String>().map(String::as_str))
            .or(garde.downcast_ref::<&str>().copied())
            .unwrap_or("une garde tombe");
        let dernier = pas.get(jeu.iter().filter(|dit| !dit.starts_with(' ')).count());
        Some(format!("{dit}\n  {}\n  {dernier:?}", jeu.join("\n  ")))
    })
}

/// Un pas de la partie, et ce qu'il casse.
fn un_pas(
    p: &Pas,
    (salle, tous): (&mut Salle, &mut [Joueur]),
    r: Regle,
    jeu: &mut Vec<String>,
) -> Option<String> {
    let qui = &mut tous[p.qui];
    let des_autres: Vec<_> = rideaux(&qui.s, false)
        .into_iter()
        .map(|t| (t.clone(), textes(&qui.s, &t)))
        .collect();
    let mut faux = None;
    if p.choix == 14 {
        let (phrase, trop_dit) =
            qui.sortir_ou_rentrer(salle, &format!("{}{}", MARQUES[p.qui], p.n), p.lequel % 4);
        jeu.push(format!("{} {phrase}", NOMS[p.qui]));
        faux = faux.or(trop_dit.map(|mot| format!("une lettre dit {mot}")));
    } else if p.choix == 17 && r.refuser {
        let phrase = match qui.dehors {
            true => "est dehors".into(),
            false => qui.refuser(salle),
        };
        jeu.push(format!("{} {phrase}", NOMS[p.qui]));
    } else {
        let phrase = qui.geste(p, r);
        jeu.push(format!("{} {phrase}", NOMS[p.qui]));
        faux = faux.or(qui.apres_son_geste(&des_autres));
    }
    qui.passes.push(qui.s.project.clone());
    if p.poste {
        let trop_dit = qui.poster(salle, p.perdues);
        jeu.push(format!(
            "  part ({} lettres, perdues {:03b})",
            salle.lettres.len(),
            p.perdues
        ));
        faux = faux.or(trop_dit.map(|mot| format!("une lettre dit {mot}")));
    }
    for (j, livre) in tous.iter_mut().zip(p.livre) {
        if livre {
            j.recevoir(salle);
        }
    }
    jeu.push(format!("  reçoivent : {:?}", &p.livre[..tous.len()]));
    faux.or_else(|| {
        let mut portes = tous.iter().zip(NOMS);
        portes.find_map(|(j, nom)| {
            let double = j.en_double().map(|t| format!("{t} est en double, {nom}"));
            double.or_else(|| {
                let t = j.sans_porte()?;
                let o: Vec<_> = j.s.onglets().map(|(i, n, _)| format!("{i}={n}")).collect();
                Some(format!(
                    "{t} n'a plus de porte, {nom} mots {:?} onglets {o:?}",
                    textes(&j.s, &t)
                ))
            })
        })
    })
}

/// Joue ces pas, puis tout livré : la phrase de ce qui ne va pas, ou `None`.
fn derouler(pas: &[Pas], r: Regle, jeu: &mut Vec<String>) -> Option<String> {
    let (mut salle, mut tous) = debut(r.joueurs);
    for p in pas {
        if let Some(faux) = un_pas(p, (&mut salle, &mut tous), r, jeu) {
            return Some(format!("{faux}\n  {}", jeu.join("\n  ")));
        }
    }
    let fin = tout_livrer(&mut salle, &mut tous, r, jeu)
        .or_else(|| ce_qui_manque(&tous, r))
        .or_else(|| {
            (!r.perdre && !r.refuser)
                .then(|| ce_qui_differe(&tous))
                .flatten()
        })?;
    for (j, nom) in tous.iter().zip(NOMS) {
        for b in &j.s.project.boards {
            let la: Vec<String> = textes(&j.s, &b.id).into_keys().collect();
            jeu.push(format!("{nom} {} {la:?}", b.id));
        }
    }
    Some(format!("{fin}\n  {}", jeu.join("\n  ")))
}

/// Chacun rentre, et tout arrive. Trois tours : ce qui se dit en réponse à la première livraison arrive aussi. Des lettres perdues
/// se redisent dès qu'une suivante revient : qui en attend encore écrit un mot de plus.
fn tout_livrer(
    salle: &mut Salle,
    tous: &mut [Joueur],
    r: Regle,
    jeu: &mut Vec<String>,
) -> Option<String> {
    let mut trop_dit = None;
    tous.iter_mut().for_each(|j| j.couper(false));
    for (j, marque) in tous.iter_mut().zip(["afin", "kfin", "mfin"]) {
        if j.dehors {
            let (phrase, dit) = j.sortir_ou_rentrer(salle, marque, 0);
            jeu.push(format!("{marque} {phrase}"));
            trop_dit = trop_dit.or(dit);
        }
    }
    for tour in 0..if r.perdre { 6 } else { 3 } {
        for (j, nom) in tous.iter_mut().zip(MARQUES) {
            if r.perdre && j.attend() {
                let main = j.s.project.boards[0].id.clone();
                let mot = format!("fin-{nom}{tour}");
                (j.s).add_annotation(&main, Annotation::text(&mot, 0.0, 0.0, &mot));
            }
            trop_dit = trop_dit.or(j.poster(salle, 0));
        }
        tous.iter_mut().for_each(|j| j.recevoir(salle));
    }
    trop_dit.map(|mot| format!("une lettre dit {mot}"))
}

/// Ce qui doit tenir même quand des lettres se sont perdues.
fn ce_qui_manque(tous: &[Joueur], r: Regle) -> Option<String> {
    tous.iter().zip(NOMS).find_map(|(j, nom)| {
        if j.attend() {
            return Some(format!("une lettre de {nom} attend encore"));
        }
        if let Some(t) = j.sans_porte() {
            let o: Vec<_> = j.s.onglets().map(|(i, n, _)| format!("{i}={n}")).collect();
            return Some(format!(
                "{t} n'a plus de porte, {nom} mots {:?} onglets {o:?}",
                textes(&j.s, &t)
            ));
        }
        let oubli = j
            .ecrits
            .iter()
            .find(|mot| !r.defaire && !a_le_mot(&j.s, mot))?;
        Some(format!("{oubli}, écrit par {nom} chez lui, n'y est plus"))
    })
}

/// Tout est arrivé : ce que les documents ne disent pas pareil.
fn ce_qui_differe(tous: &[Joueur]) -> Option<String> {
    let a_tous = |s: &Store| -> BTreeMap<String, BTreeMap<String, String>> {
        let boards = s
            .project
            .boards
            .iter()
            .filter(|b| rideau_dit(&b.id).is_none());
        boards.map(|b| (b.id.clone(), textes(s, &b.id))).collect()
    };
    let premier = montres(&tous[0].s);
    tous.iter().zip(NOMS).find_map(|(j, nom)| {
        let faux = if a_tous(&j.s) != a_tous(&tous[0].s) {
            "le canevas diffère"
        } else if montres(&j.s) != premier {
            "les rideaux ouverts diffèrent"
        } else if j.s.onglets().any(|(id, ..)| rideau_dit(id).is_some()) {
            "un onglet que personne n'a créé"
        } else {
            return None;
        };
        Some(format!("{faux}, chez {nom}"))
    })
}

fn regle(joueurs: usize, defaire: bool, perdre: bool) -> Regle {
    Regle {
        joueurs,
        defaire,
        perdre,
        refuser: false,
        rendre: false,
        coller: false,
    }
}

/// La même, où la salle refuse d'écrire.
fn avec_des_refus(r: Regle) -> Regle {
    Regle { refuser: true, ..r }
}

/// La même, où l'on rend un nœud à un moment d'avant.
fn avec_des_noeuds_rendus(r: Regle) -> Regle {
    Regle { rendre: true, ..r }
}

/// La même, où l'on copie et colle.
fn avec_des_collages(r: Regle) -> Regle {
    Regle { coller: true, ..r }
}

/// Une partie de vingt-quatre pas ; la chute, réduite aux pas qui comptent.
fn partie(graine: u64, regle: Regle) -> Option<String> {
    let mut h = Hasard::de(graine);
    let mut pas: Vec<Pas> = (0..24).map(|n| tirer(&mut h, n, regle)).collect();
    jouer(&pas, regle)?;
    let mut i = 0;
    while i < pas.len() {
        let mut moins = pas.clone();
        moins.remove(i);
        if jouer(&moins, regle).is_some() {
            (pas, i) = (moins, 0);
        } else {
            i += 1;
        }
    }
    Some(format!(
        "graine {graine}, {regle:?} : {}",
        jouer(&pas, regle)?
    ))
}

/// Ces graines, sous chacune de ces règles : la première chute.
fn parties(graines: std::ops::Range<u64>, regles: &[Regle]) {
    for graine in graines {
        for r in regles {
            if let Some(chute) = partie(graine, *r) {
                panic!("{chute}");
            }
        }
    }
}

/// **Rien ne se perd et tous finissent pareils**, quel que soit le moment où chacun ouvre, reprend, sort et revient.
#[test]
fn partager_4_singe_a_deux_rien_ne_se_perd() {
    parties(0..1500, &[regle(2, false, false), regle(2, true, false)]);
}

/// **Avec le second appareil d'Alice** : il ne touche pas aux rideaux qu'elle a ouverts d'ailleurs, sauf à retirer leur membrane.
#[test]
fn partager_4_singe_a_trois_chaque_appareil_garde_les_siens() {
    parties(0..1500, &[regle(3, false, false), regle(3, true, false)]);
}

/// **Le réseau perd des lettres** : ce qui est écrit dans un rideau fermé ne part pas pour autant, et chacun garde sa porte.
#[test]
fn partager_4_singe_des_lettres_se_perdent() {
    let regles = [(2, false), (2, true), (3, false), (3, true)];
    parties(0..750, &regles.map(|(n, defaire)| regle(n, defaire, true)));
}

/// **On rend un seul nœud à un moment d'avant** : ce qui n'était que pour soi ne part que si le bouton l'a dit, un nœud revenu n'en
/// recouvre aucun, et le rideau d'un autre ne bouge pas.
#[test]
fn partager_4_singe_un_seul_noeud_revient() {
    let regles = [(2, false), (2, true), (3, false), (3, true)];
    let regles = regles.map(|(n, perdre)| avec_des_noeuds_rendus(regle(n, false, perdre)));
    parties(0..1000, &regles);
}

/// **On copie, on coupe, on colle**, d'un rideau fermé au tableau de tous et retour : ce qui n'est collé que chez soi n'est lu que
/// de soi, une membrane copiée n'emporte pas ce que dit son rideau, et tous finissent pareils.
#[test]
fn partager_4_singe_copier_et_coller() {
    let regles = [(2, false), (2, true), (3, false), (3, true)];
    let regles = regles.map(|(n, defaire)| avec_des_collages(regle(n, defaire, false)));
    parties(0..1000, &regles);
}

/// **La salle se met à refuser ce que l'un d'eux écrit** : ses rideaux gardent leur porte, et ce qu'il a écrit fermé ne bouge pas.
#[test]
fn partager_4_singe_la_salle_refuse_d_ecrire() {
    let regles = [(2, false), (2, true), (3, false), (3, true)];
    let regles = regles.map(|(n, defaire)| avec_des_refus(regle(n, defaire, false)));
    parties(0..750, &regles);
    for graine in [40_010_106, 40_103_804, 70_046_940, 70_104_905] {
        parties(graine..graine + 1, &regles);
    }
}

/// **Les parties qui sont tombées**, trop rares pour les épreuves de tous les jours.
#[test]
fn partager_4_singe_celles_qui_sont_tombees() {
    let regles = [(2, false), (2, true), (3, false), (3, true)]
        .map(|(n, defaire)| [false, true].map(|p| regle(n, defaire, p)))
        .concat();
    for graine in [
        815,
        1005,
        1657,
        7117,
        8199,
        9991,
        10278,
        11871,
        14948,
        16683,
        107_839,
        10_020_697,
        60_021_281,
        70_046_940,
        70_104_905,
        410_072_523,
        490_401_940,
    ] {
        parties(graine..graine + 1, &regles);
    }
}

/// **Bien plus de parties**, une part par cœur : `GRAINES=0..120000 cargo test … singe_long -- --ignored`. Dit chaque chute.
#[test]
#[ignore = "à la main : deux à quatre minutes"]
fn partager_4_singe_long() {
    let bornes = std::env::var("GRAINES").unwrap_or_else(|_| "0..120000".into());
    let (de, a) = bornes.split_once("..").expect("GRAINES=de..a");
    let (de, a): (u64, u64) = (de.parse().unwrap(), a.parse().unwrap());
    let coeurs = std::thread::available_parallelism().map_or(4, |n| n.get() as u64);
    let chutes: Vec<String> = std::thread::scope(|s| {
        let parts: Vec<_> = (0..coeurs)
            .map(|k| {
                s.spawn(move || {
                    let graines = (de + k..a).step_by(coeurs as usize);
                    let regles = [(2, false), (2, true), (3, false), (3, true)]
                        .map(|(n, defaire)| {
                            let [sans, perdre] = [false, true].map(|p| regle(n, defaire, p));
                            let rendre = avec_des_noeuds_rendus(sans);
                            [
                                sans,
                                perdre,
                                avec_des_refus(sans),
                                rendre,
                                avec_des_collages(sans),
                            ]
                        })
                        .concat();
                    let jeux = graines.flat_map(|g| regles.iter().map(move |r| partie(g, *r)));
                    jeux.flatten().collect::<Vec<_>>()
                })
            })
            .collect();
        (parts.into_iter())
            .flat_map(|p| p.join().unwrap())
            .collect()
    });
    let toutes = chutes.join("\n\n");
    assert!(chutes.is_empty(), "{} chute(s)\n{toutes}", chutes.len());
}
