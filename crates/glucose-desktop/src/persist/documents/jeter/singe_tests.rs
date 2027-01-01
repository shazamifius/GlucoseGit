//! **Le singe des documents** (fiches 693 et 732) : il écrit des textes numérotés, ouvre, crée, jette, reprend, ferme et relance, au
//! hasard. À la fin, chaque texte est quelque part : parmi les documents, ou parmi les jetés s'il a été jeté et pas repris.
//!
//! Au téléphone, où rien ne se demande : c'est la règle que le bureau suivra. `GRAINES=1000` pour une longue course.

use super::*;
use crate::persist::close::{Apres, Ensuite};
use crate::persist::disque::tests::dossier;
use crate::persist::documents::les_documents;
use glucose_core::types::Annotation;
use std::collections::BTreeSet;

type Textes = BTreeSet<String>;

struct Singe {
    d: PathBuf,
    app: GlucoseApp,
    hasard: u64,
    ecrits: usize,
    /// Ce qui a été jeté, et pas repris.
    jetes: Textes,
    recit: Vec<String>,
}

fn chez(d: &Path) -> GlucoseApp {
    let mut app = GlucoseApp::new();
    app.habiter(d);
    app.ui.documents_ranges = true;
    app.retrouver_le_travail(None);
    app
}

fn textes_de(app: &GlucoseApp) -> Textes {
    let tableaux = app.store.project.boards.iter();
    let textes = tableaux.flat_map(|b| b.annotations.iter().map(|a| a.id().to_string()));
    textes.filter(|id| id.starts_with("singe-")).collect()
}

/// Ce que porte un fichier, lu par un autre Glucose, qui n'y écrit rien.
fn textes_du_fichier(chemin: &Path) -> Textes {
    let mut lecteur = GlucoseApp::new();
    lecteur.open_from(chemin.to_path_buf());
    textes_de(&lecteur)
}

impl Singe {
    fn tirer(&mut self, parmi: usize) -> usize {
        // xorshift : le même récit pour la même graine.
        self.hasard ^= self.hasard << 13;
        self.hasard ^= self.hasard >> 7;
        self.hasard ^= self.hasard << 17;
        (self.hasard >> 16) as usize % parmi.max(1)
    }

    fn un_document(&mut self) -> Option<PathBuf> {
        let tous = les_documents(&self.app.disque.documents);
        let i = self.tirer(tous.len());
        tous.get(i).cloned()
    }

    fn un_geste(&mut self) {
        let geste = self.tirer(9);
        self.recit.push(format!("{geste}"));
        match geste {
            0..=2 => {
                self.ecrits += 1;
                let id = format!("singe-{}", self.ecrits);
                let t = self.app.store.project.active_board_id.clone();
                let texte = Annotation::text(id, 0.0, 0.0, "un mot");
                self.app.store.add_annotation(&t, texte);
            }
            3 => self.app.laisser_puis(Ensuite::Vierge),
            4 => {
                if let Some(lequel) = self.un_document() {
                    self.app.laisser_puis(Ensuite::Ouvrir(lequel));
                }
            }
            5 => {
                self.app.consigner();
                if self.app.se_jette() {
                    self.jetes.extend(textes_de(&self.app));
                    self.app.jeter_ce_document();
                }
            }
            6 => {
                let ouvert = self.app.project_path.clone();
                let autre = self.un_document().filter(|c| Some(c) != ouvert.as_ref());
                if let Some(lequel) = autre {
                    self.jetes.extend(textes_du_fichier(&lequel));
                    self.app.jeter_le_document(&lequel);
                }
            }
            7 => {
                let tous = corbeille::les_jetes(&self.app.disque.documents);
                let i = self.tirer(tous.len());
                if let Some(j) = tous.get(i) {
                    let repris = textes_du_fichier(&j.ou);
                    self.jetes.retain(|t| !repris.contains(t));
                    self.app.reprendre_un_jete(j.clone(), false);
                }
            }
            _ => self.relancer(),
        }
        self.app.ui.question = None;
    }

    /// Fermé par la croix, ou tué une fois son dernier geste écrit.
    fn relancer(&mut self) {
        self.app.consigner();
        if self.tirer(2) == 0 {
            self.app.fermer_puis(Apres::Quitter);
        }
        if let Some(e) = &self.app.disque.ecriture {
            e.synchroniser().expect("écrit");
        }
        self.app = GlucoseApp::new();
        self.app = chez(&self.d);
    }

    fn verifier(mut self, graine: u64) {
        self.relancer();
        let documents = self.app.disque.documents.clone();
        let mut gardes = textes_de(&self.app);
        for c in les_documents(&documents) {
            gardes.extend(textes_du_fichier(&c));
        }
        // Un travail sans nom que le lancement n'a pas rouvert attend dans les brouillons.
        for c in les_documents(&self.app.disque.brouillons) {
            gardes.extend(textes_du_fichier(&c));
        }
        let mut a_la_corbeille = Textes::new();
        for j in corbeille::les_jetes(&documents) {
            a_la_corbeille.extend(textes_du_fichier(&j.ou));
        }
        let recit = self.recit.join(" ");
        for n in 1..=self.ecrits {
            let id = format!("singe-{n}");
            let (ou, dit) = match self.jetes.contains(&id) {
                true => (&a_la_corbeille, "jeté"),
                false => (&gardes, "gardé"),
            };
            assert!(
                ou.contains(&id),
                "graine {graine} : {id}, {dit}, est perdu. Gestes : {recit}"
            );
        }
    }
}

#[test]
fn singe_732_aucun_texte_ne_se_perd() {
    let graines = std::env::var("GRAINES").ok().and_then(|g| g.parse().ok());
    for graine in 1..=graines.unwrap_or(25u64) {
        let d = dossier(&format!("singe-732-{graine}"));
        let app = chez(&d);
        let mut singe = Singe {
            d: d.clone(),
            app,
            hasard: graine.wrapping_mul(0x9E37_79B9_7F4A_7C15),
            ecrits: 0,
            jetes: Textes::new(),
            recit: Vec::new(),
        };
        for _ in 0..30 {
            singe.un_geste();
        }
        singe.verifier(graine);
        let _ = std::fs::remove_dir_all(&d);
    }
}
