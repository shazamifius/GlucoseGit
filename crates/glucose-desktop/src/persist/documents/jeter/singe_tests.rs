//! **Le singe des documents** (fiches 693 et 732) : il écrit des textes numérotés, ouvre, crée, jette, reprend, ferme et relance, au
//! hasard. À la fin, chaque texte est quelque part : parmi les documents, ou parmi les jetés s'il a été jeté et pas repris. Et
//! chaque partage est retrouvé par son document, d'où qu'il revienne.
//!
//! Au téléphone comme au bureau, où rien ne se demande non plus (fiche 743). `GRAINES=1000` pour une longue course.

use super::*;
use crate::app::collaborer::reprise::{lire, retenir, Souvenir};
use crate::persist::close::{Apres, Ensuite};
use crate::persist::disque::tests::dossier;
use crate::persist::documents::les_documents;
use glucose_core::types::Annotation;
use std::collections::BTreeSet;

type Textes = BTreeSet<String>;

struct Singe {
    telephone: bool,
    d: PathBuf,
    app: GlucoseApp,
    hasard: u64,
    ecrits: usize,
    /// Ce qui a été jeté, et pas repris.
    jetes: Textes,
    corbeille: Vec<Jete>,
    /// Chaque partage : son code, et un texte que son document porte.
    partages: Vec<(String, String)>,
    recit: Vec<String>,
}

fn chez(d: &Path, telephone: bool) -> GlucoseApp {
    let mut app = GlucoseApp::new();
    app.habiter(d);
    app.ui.documents_ranges = telephone;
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

    fn ecrire(&mut self) -> String {
        self.ecrits += 1;
        let id = format!("singe-{}", self.ecrits);
        let t = self.app.store.project.active_board_id.clone();
        let texte = Annotation::text(id.clone(), 0.0, 0.0, "un mot");
        self.app.store.add_annotation(&t, texte);
        self.app.consigner();
        id
    }

    /// Ce que son fichier emporte : ce qui s'est écrit à côté reste.
    fn ce_qui_part(&self) -> Textes {
        let a_cote = (self.app.disque.ecriture.as_ref()).is_some_and(|e| e.brouillon);
        match &self.app.project_path {
            Some(chemin) if a_cote => textes_du_fichier(chemin),
            _ => textes_de(&self.app),
        }
    }

    /// Le document qu'on regarde entre dans un partage à lui.
    fn partager(&mut self) {
        let Some(document) = self
            .app
            .project_path
            .as_ref()
            .map(|c| c.display().to_string())
        else {
            return;
        };
        let connu = lire(&self.app.disque.canevas, &document).is_some();
        if connu
            || self
                .app
                .disque
                .ecriture
                .as_ref()
                .is_none_or(|e| e.brouillon)
        {
            return;
        }
        let texte = self.ecrire();
        let e = self.app.disque.ecriture.as_ref().expect("il s'écrit");
        e.synchroniser().expect("écrit");
        let s = Souvenir {
            code: format!("code-{texte}"),
            trace: Some(e.trace()),
            ..Default::default()
        };
        retenir(&self.app.disque.canevas, &document, Some(&s)).expect("retenu");
        self.partages.push((s.code, texte));
    }

    /// Ni son fichier ni un brouillon ne prennent ce qu'il écrit, et il jette : rien ne part. Puis le disque revient.
    fn jeter_sans_disque(&mut self) {
        let Some(chemin) = self.app.project_path.clone() else {
            return;
        };
        self.app.lacher_son_fichier(&chemin);
        let mur = self.d.join("un mur");
        std::fs::write(&mur, "un fichier").expect("écrit");
        let brouillons = std::mem::replace(&mut self.app.disque.brouillons, mur.join("brouillons"));
        self.ecrire();
        self.app.jeter_ce_document();
        self.app.disque.brouillons = brouillons;
        self.ecrire();
    }

    fn un_geste(&mut self) {
        let geste = self.tirer(11);
        self.recit.push(format!("{geste}"));
        match geste {
            0..=2 => {
                self.ecrire();
            }
            3 => {
                self.app.laisser_puis(Ensuite::Vierge);
                self.rien_ne_se_demande();
            }
            4 => {
                if let Some(lequel) = self.un_document() {
                    self.app.laisser_puis(Ensuite::Ouvrir(lequel));
                    self.rien_ne_se_demande();
                }
            }
            5 => {
                self.app.consigner();
                if self.app.se_jette() {
                    let textes = self.ce_qui_part();
                    self.jeter(textes, |app| app.jeter_ce_document());
                }
            }
            6 => {
                let ouvert = self.app.project_path.clone();
                let autre = self.un_document().filter(|c| Some(c) != ouvert.as_ref());
                if let Some(lequel) = autre {
                    let textes = textes_du_fichier(&lequel);
                    self.jeter(textes, |app| app.jeter_le_document(&lequel));
                }
            }
            7 => {
                let i = self.tirer(self.corbeille.len());
                if i < self.corbeille.len() {
                    let j = self.corbeille.remove(i);
                    let repris = textes_du_fichier(&j.ou);
                    self.jetes.retain(|t| !repris.contains(t));
                    self.app.reprendre_un_jete(j, false);
                }
            }
            8 => self.partager(),
            9 => self.jeter_sans_disque(),
            _ => self.relancer(),
        }
        self.app.ui.question = None;
    }

    /// Un Windows peut refuser sa Corbeille : ce qui n'est pas parti est gardé.
    fn jeter(&mut self, textes: Textes, geste: impl FnOnce(&mut GlucoseApp)) {
        self.app.disque.jete = None;
        geste(&mut self.app);
        if let Some(d) = &self.app.disque.jete {
            self.corbeille.push(d.jete.clone());
            self.jetes.extend(textes);
        }
    }

    fn rien_ne_se_demande(&self) {
        let titre = self.app.ui.question.as_ref().map(|(q, _)| &q.titre);
        assert!(titre.is_none(), "{titre:?} : {}", self.recit.join(" "));
    }

    /// Fermé par la croix, ou tué une fois son dernier geste écrit.
    fn relancer(&mut self) {
        self.app.consigner();
        if self.tirer(2) == 0 {
            self.app.fermer_puis(Apres::Quitter);
            self.rien_ne_se_demande();
        }
        if let Some(e) = &self.app.disque.ecriture {
            e.synchroniser().expect("écrit");
        }
        self.app = GlucoseApp::new();
        self.app = chez(&self.d, self.telephone);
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
        for j in &self.corbeille {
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
        self.verifier_les_partages(graine);
    }

    /// Chaque jeté repris, l'un de ceux qui portent son texte ouvre ce partage.
    fn verifier_les_partages(&mut self, graine: u64) {
        self.app.adopter_un_document_vierge();
        let documents = self.app.disque.documents.clone();
        let jetes = match self.telephone {
            true => corbeille::les_jetes(&documents),
            // Au bureau, la Corbeille du système ne se relit pas : c'est lui qui s'en souvient.
            false => std::mem::take(&mut self.corbeille),
        };
        for j in jetes {
            self.app.reprendre_un_jete(j, false);
        }
        let mut ouverts = BTreeSet::new();
        for c in les_documents(&documents) {
            self.app.open_from(c.clone());
            let s = lire(&self.app.disque.canevas, &c.display().to_string());
            let code = s.map(|s| s.code).unwrap_or_default();
            ouverts.extend(textes_de(&self.app).into_iter().map(|t| (code.clone(), t)));
        }
        for p in &self.partages {
            let recit = self.recit.join(" ");
            assert!(
                ouverts.contains(p),
                "graine {graine} : {p:?} est perdu. Gestes : {recit}"
            );
        }
    }
}

#[test]
fn singe_732_aucun_texte_ne_se_perd() {
    let graines = std::env::var("GRAINES").ok().and_then(|g| g.parse().ok());
    for graine in 1..=graines.unwrap_or(25u64) {
        for telephone in [true, false] {
            une_graine(graine, telephone);
        }
    }
}

fn une_graine(graine: u64, telephone: bool) {
    let d = dossier(&format!("singe-732-{graine}-{telephone}"));
    let app = chez(&d, telephone);
    let mut singe = Singe {
        telephone,
        corbeille: Vec::new(),
        d: d.clone(),
        app,
        hasard: graine.wrapping_mul(0x9E37_79B9_7F4A_7C15),
        ecrits: 0,
        jetes: Textes::new(),
        partages: Vec::new(),
        recit: Vec::new(),
    };
    for _ in 0..30 {
        singe.un_geste();
    }
    singe.verifier(graine);
    let _ = std::fs::remove_dir_all(&d);
}
