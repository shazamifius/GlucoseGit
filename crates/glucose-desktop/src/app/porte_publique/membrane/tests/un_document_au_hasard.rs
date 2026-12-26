//! ACCES-6, **au hasard** : tout ce qui arrive à un document, et tout ce qu'une IA en reçoit, dans tous les ordres. Jamais un mot
//! d'un document qu'il n'a pas accordé, jamais rien d'écrit dedans ; et toujours ceux qu'il a accordés.

use super::question::*;
use super::un_document::*;
use super::*;
use crate::interactions::question::tests::repondre;
use crate::persist::disque::tests::noter;
use crate::ui::question::{Reponse as Touche, Suite};
use glucose_core::hasard::Hasard;
use std::collections::HashSet;

const META: &str = "https://meta.ai/mcp";

/// Un document se reconnaît à son fichier et à sa naissance : les deux à la fois.
type Nom = (usize, usize);

struct Partie {
    porte: Porte,
    d: PathBuf,
    /// Par fichier : où il est (rien, pour un brouillon), et la naissance de ce qu'il porte.
    fichiers: Vec<(Option<PathBuf>, usize)>,
    ici: usize,
    accordes: HashSet<Nom>,
    /// Ceux qui ne valent que jusqu'à la fermeture : accordés sans nom.
    cette_fois: HashSet<Nom>,
    refuses: HashSet<Nom>,
    /// Celui que nomme la question posée : « Enregistrer sous » peut l'avoir quitté depuis.
    demande: Nom,
    faits: Vec<String>,
}

impl Partie {
    fn neuve(graine: u64) -> Self {
        let (porte, a, b) = deux(&format!("acces-580-hasard-{graine}"), celui);
        Self {
            d: a.parent().expect("un dossier").to_path_buf(),
            porte,
            fichiers: vec![(Some(a), 0), (Some(b), 1)],
            ici: 0,
            accordes: HashSet::from([(0, 0)]),
            cette_fois: HashSet::new(),
            refuses: HashSet::new(),
            demande: (0, 0),
            faits: Vec::new(),
        }
    }

    fn nom(&self) -> Nom {
        (self.ici, self.fichiers[self.ici].1)
    }

    /// Un des fichiers qui ont un nom, et son chemin.
    fn un_fichier(&self, tire: u64) -> (usize, PathBuf) {
        let nommes = self.fichiers.iter().enumerate();
        let nommes = nommes.filter_map(|(i, (c, _))| Some((i, c.clone()?)));
        let nommes: Vec<_> = nommes.collect();
        nommes[(tire >> 8) as usize % nommes.len()].clone()
    }

    /// Un fichier de plus, qui porte ce que porte `de`.
    fn de_plus(&mut self, chemin: PathBuf, de: usize) -> usize {
        self.fichiers.push((Some(chemin), self.fichiers[de].1));
        self.fichiers.len() - 1
    }

    /// Ce qui arrive aux documents.
    fn aux_documents(&mut self, pas: usize, tire: u64) -> String {
        let (lequel, chemin) = self.un_fichier(tire);
        let app = &mut self.porte.app;
        let neuf = self.d.join(format!("n{pas}.glucose"));
        match tire % 10 {
            0 | 1 => {
                app.ui.question = None;
                app.open_from(chemin);
                self.ici = lequel;
                format!("ouvre {lequel}")
            }
            2 => {
                image_suivante(app);
                std::fs::copy(chemin, &neuf).expect("copié");
                format!("copie {lequel} : {}", self.de_plus(neuf, lequel))
            }
            3 => {
                let Some(la) = app.project_path.clone() else {
                    return "ne renomme pas un brouillon".into();
                };
                app.renommer_le_document(&la, &format!("n{pas}"));
                // Renommer se fait depuis la liste des documents, et y revient.
                app.ui.question = None;
                self.fichiers[self.ici].0 = app.project_path.clone();
                "renomme".into()
            }
            4 if lequel != self.ici => {
                std::fs::rename(chemin, &neuf).expect("déplacé");
                self.fichiers[lequel].0 = Some(neuf);
                format!("déplace {lequel}, fermé")
            }
            5 if lequel != self.ici => {
                // Le même fichier, un autre document dedans : ce que fait une synchronisation.
                image_suivante(app);
                let (de, source) = self.un_fichier(tire >> 16);
                if de == lequel {
                    return "ne verse rien".into();
                }
                // Les octets seuls : sur un Mac, `copy` ramène aussi la date de naissance (`plateforme::numero`).
                let octets = std::fs::read(source).expect("lu");
                std::fs::write(chemin, octets).expect("versé");
                self.fichiers[lequel].1 = self.fichiers[de].1;
                format!("verse {de} dans {lequel}")
            }
            6 => {
                document::alleger(app);
                "allège".into()
            }
            7 => {
                let brouillon = app.project_path.is_none();
                app.save_to(neuf.clone());
                if brouillon {
                    self.fichiers[self.ici].0 = Some(neuf);
                    return "nomme le brouillon".into();
                }
                self.ici = self.de_plus(neuf, self.ici);
                format!("enregistre sous : {}", self.ici)
            }
            8 if app.project_path.is_some() => {
                app.ui.question = None;
                page_neuve(app);
                noter(app, "mot", "le mot du brouillon");
                image_suivante(app);
                self.fichiers.push((None, 10 + pas));
                self.ici = self.fichiers.len() - 1;
                format!("page neuve : {}", self.ici)
            }
            9 => {
                app.restaurer_le_geste((tire >> 8) as usize % 2);
                image_suivante(app);
                "remonte le temps".into()
            }
            _ => "rien".into(),
        }
    }

    /// Ce qui arrive à l'accès.
    fn a_l_acces(&mut self, tire: u64) -> String {
        let nom = self.nom();
        let app = &mut self.porte.app;
        // Ce que la question a dit compte : posée pour un brouillon, elle ne donne que cette fois.
        let demande = match &app.ui.question {
            Some((_, Suite::AccordPublic(e))) => Some(e.ici.enregistre),
            _ => None,
        };
        match (tire % 4, demande) {
            (0 | 1, Some(enregistre)) => {
                let oui = tire >> 40 & 1 == 0;
                repondre(app, if oui { AUTORISER } else { Touche::Annuler });
                if !oui {
                    self.refuses.insert(self.demande);
                } else if self.demande == nom && self.accordes.insert(nom) && !enregistre {
                    self.cette_fois.insert(nom);
                }
                format!("répond {oui}")
            }
            (2, _) if self.accordes.len() > 1 => {
                let tenu = app.document_tenu().expect("un numéro");
                let repris = app.sur_l_etat_de_la_porte(|e| e.fermer_un_document(META, &tenu));
                let la = self.accordes.remove(&nom);
                assert_eq!(repris.is_some(), la, "reprend, après {:?}", self.faits);
                self.cette_fois.remove(&nom);
                "reprend".into()
            }
            _ => "rien".into(),
        }
    }

    /// Glucose se ferme, et se rouvre sur un de ses documents.
    fn relancer(mut self, tire: u64) -> Self {
        if self.porte.app.project_path.is_none() {
            return self;
        }
        let (lequel, chemin) = self.un_fichier(tire);
        self.porte = document::ailleurs(self.porte, &self.d, &chemin);
        self.ici = lequel;
        let finis = std::mem::take(&mut self.cette_fois);
        self.accordes.retain(|nom| !finis.contains(nom));
        self.refuses.clear();
        self.faits.push(format!("relance sur {lequel}"));
        self
    }

    /// L'IA lit, puis écrit.
    fn juger(&mut self, pas: usize) {
        let a_lui = self.accordes.contains(&self.nom());
        let deja = self.porte.app.ui.question.is_some();
        let dit = lire(&mut self.porte);
        if !deja {
            self.demande = self.nom();
        }
        let faits = &self.faits;
        assert_eq!(!dit.contains(PAS_OUVERT), a_lui, "{faits:?} : {dit}");
        assert!(a_lui || !dit.contains("le mot d"), "{faits:?} : {dit}");
        let demande = matches!(
            self.porte.app.ui.question,
            Some((_, Suite::AccordPublic(_)))
        );
        let refuse = self.refuses.contains(&self.nom());
        let la = demande && self.demande == self.nom();
        assert!(!(la && (a_lui || refuse)), "redemande : {faits:?}");
        assert!(demande || a_lui || refuse, "ne demande pas : {faits:?}");

        let version = self.porte.app.store.version;
        let pose = [("id", format!("ia-{pas}")), ("texte", "posé".into())];
        let pose = Json::objet(pose.map(|(k, v)| (k, Json::from(v))));
        self.porte.appeler("glucose_poser_texte", &pose);
        let ecrit = self.porte.app.store.version != version;
        assert_eq!(ecrit, a_lui, "écrit : {:?}", self.faits);
    }
}

/// `GRAINES=600` : vingt-cinq fois plus de parties, à la main.
#[test]
fn acces_580_au_hasard_jamais_un_document_pas_accorde() {
    let graines = std::env::var("GRAINES").ok().and_then(|n| n.parse().ok());
    let par_part = graines.unwrap_or(24) / 4;
    std::thread::scope(|s| {
        for part in 0..4 {
            s.spawn(move || (0..par_part).for_each(|n| partie(4 * n + part)));
        }
    });
}

fn partie(graine: u64) {
    let mut h = Hasard::de(graine);
    let mut p = Partie::neuve(graine);
    for pas in 0..40 {
        let (quoi, tire) = (h.suivant(), h.suivant());
        let fait = match quoi % 12 {
            0..=5 => p.aux_documents(pas, tire),
            6..=10 => p.a_l_acces(tire),
            _ => {
                p = p.relancer(tire);
                continue;
            }
        };
        p.faits.push(fait);
        p.juger(pas);
    }
}
