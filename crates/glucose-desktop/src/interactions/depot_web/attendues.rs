//! **Une image qui manque se redemande** (🐞 545).
//!
//! La nuit du 31/12, il a partagé trente et une épingles depuis son téléphone, reparti aussitôt vers Pinterest à chaque
//! fois : dix-huit n'ont eu que leur texte et leur lien. Android endort une application qu'on quitte, un téléchargement
//! coupé échoue, et rien ne le redemandait — la page attendue ne vivait qu'en mémoire. Et une page venue sans l'image
//! qu'elle annonce passait pour réussie.
//!
//! **Ce qui manque s'écrit ici**, dans un fichier de l'appareil, dès que l'adresse se pose ; il en sort quand l'image est
//! là, ou quand on sait qu'il n'y en a pas. Au retour dans Glucose, au retour du réseau, à l'ouverture du document, et
//! d'elle-même un moment après un échec, la recherche repart **dans le même bloc**.
//!
//! Aucun document n'est nommé : une attente est à celui où son texte se retrouve, tel qu'on l'avait laissé. Ses mots à lui
//! ne se remplacent donc jamais : un texte retouché ne se retrouve plus.

use super::Voulu;
use crate::app::GlucoseApp;
use crate::plateforme::rapatrier;
use crate::ui::choix_de_page::{Mots, PagePosee};
use glucose_core::types::Annotation;
use std::collections::HashSet;
use std::path::Path;
use std::time::{Duration, Instant};

const FICHIER: &str = "images-attendues.txt";
/// Combien de recherches à la fois : dix-huit pages d'un coup, et le site refuse tout.
const ENSEMBLE: usize = 3;
/// Après tant de recherches, l'image ne viendra pas : le lien reste, « Remplacer par l'image » aussi.
const ESSAIS: u32 = 12;
/// Le fichier ne garde que les dernières.
const GARDEES: usize = 200;
/// Le premier délai après un échec, doublé à chaque tour jusqu'au dernier.
const DELAI: Duration = Duration::from_secs(5);
const DELAI_MAX: Duration = Duration::from_secs(300);

/// **Une image attendue** : où est son texte, ce qu'il dit, et l'adresse d'où elle vient.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Attendue {
    board: String,
    texte: String,
    photo: String,
    adresse: String,
    /// Ce que le texte dit, tel que Glucose l'a posé.
    pose: String,
    /// Les mots partagés avec l'adresse, sans elle.
    seuls: String,
    essais: u32,
}

/// Les images attendues, et quand les redemander.
#[derive(Debug, Default)]
pub struct Attendues {
    liste: Vec<Attendue>,
    chargee: bool,
    /// Celles que ce tour a déjà redemandées.
    tour: HashSet<String>,
    /// Le document où elles ont été cherchées : un autre qu'on ouvre a les siennes.
    pour: String,
    /// Le prochain tour, et le délai qui l'a posé.
    prochain: Option<(Instant, Duration)>,
}

impl Attendue {
    fn ecrire(&self) -> String {
        let essais = self.essais.to_string();
        [
            &essais,
            &self.board,
            &self.texte,
            &self.photo,
            &self.adresse,
            &self.pose,
            &self.seuls,
        ]
        .map(|c| {
            c.replace('\\', "\\\\")
                .replace('\n', "\\n")
                .replace('\t', "\\t")
        })
        .join("\t")
    }

    fn lire(ligne: &str) -> Option<Self> {
        let mut champs = ligne.split('\t').map(relire);
        let essais = champs.next()?.parse().ok()?;
        let mut suivant = || champs.next();
        Some(Self {
            essais,
            board: suivant()?,
            texte: suivant()?,
            photo: suivant()?,
            adresse: suivant()?,
            pose: suivant()?,
            seuls: suivant()?,
        })
    }
}

/// L'inverse de l'écriture d'un champ.
fn relire(champ: &str) -> String {
    let mut lu = String::with_capacity(champ.len());
    let mut suite = champ.chars();
    while let Some(c) = suite.next() {
        match (c, c == '\\') {
            (_, true) => match suite.next() {
                Some('n') => lu.push('\n'),
                Some('t') => lu.push('\t'),
                Some(autre) => lu.push(autre),
                None => {}
            },
            (c, false) => lu.push(c),
        }
    }
    lu
}

/// Celles qu'un lancement d'avant attendait encore. Un dossier de réglages vide n'en a pas (🐞 281).
fn retenues(reglages: &Path) -> Vec<Attendue> {
    if reglages.as_os_str().is_empty() {
        return Vec::new();
    }
    let lu = std::fs::read_to_string(reglages.join(FICHIER)).unwrap_or_default();
    lu.lines().filter_map(Attendue::lire).collect()
}

fn retenir(reglages: &Path, liste: &[Attendue]) -> std::io::Result<()> {
    if reglages.as_os_str().is_empty() {
        return Ok(());
    }
    std::fs::create_dir_all(reglages)?;
    let debut = liste.len().saturating_sub(GARDEES);
    let texte: String = (liste[debut..].iter()).map(|a| a.ecrire() + "\n").collect();
    crate::persist::atomic::ecrire_d_un_bloc(&reglages.join(FICHIER), texte.as_bytes())
}

impl GlucoseApp {
    /// **Cette page attend son image** : retenu avant même que la recherche parte, elle peut ne jamais revenir.
    pub(super) fn attendre_l_image(&mut self, rang: usize) {
        let page = self.ui.pages[rang].clone();
        let Some(pose) = self.texte_pose(&page.board, &page.texte) else {
            return;
        };
        // Sa recherche part, ou vient d'échouer : elle a eu son tour.
        self.depot.attendues.tour.insert(page.texte.clone());
        let liste = &mut self.depot.attendues.liste;
        let avant = liste.iter().position(|a| a.texte == page.texte);
        let essais = avant.map_or(0, |r| liste.remove(r).essais);
        liste.push(Attendue {
            board: page.board,
            texte: page.texte,
            photo: page.photo,
            adresse: page.adresse,
            pose,
            seuls: page.mots.map(|m| m.seuls).unwrap_or_default(),
            essais,
        });
        self.retenir_les_attendues();
    }

    /// **Cette image n'est plus attendue** : elle est là, ou il n'y en a pas.
    pub(super) fn ne_plus_attendre(&mut self, texte: &str) {
        let avant = self.depot.attendues.liste.len();
        self.depot.attendues.liste.retain(|a| a.texte != texte);
        if self.depot.attendues.liste.len() != avant {
            self.retenir_les_attendues();
        }
    }

    /// **Elle n'est pas venue** : elle compte un essai, et un autre tour viendra. Rend le compte, ou rien si l'on y renonce.
    pub(super) fn attendre_encore(&mut self, rang: usize) -> Option<u32> {
        self.attendre_l_image(rang);
        let texte = self.ui.pages[rang].texte.clone();
        let attendues = &mut self.depot.attendues;
        let a = attendues.liste.iter_mut().find(|a| a.texte == texte)?;
        a.essais += 1;
        let essais = a.essais;
        if essais >= ESSAIS {
            self.ne_plus_attendre(&texte);
            return None;
        }
        self.retenir_les_attendues();
        self.poser_le_prochain_tour();
        Some(essais)
    }

    fn retenir_les_attendues(&self) {
        if let Err(e) = retenir(&self.lancement.reglages, &self.depot.attendues.liste) {
            crate::dire_erreur!("[Glucose] images attendues : la liste ne s'écrit pas : {e}");
        }
    }

    pub(super) fn texte_pose(&self, board: &str, id: &str) -> Option<String> {
        match self.store.project.annotation(board, id)? {
            Annotation::Text { text, .. } => Some(text.clone()),
            _ => None,
        }
    }

    /// Le prochain tour, une fois le délai passé : au repos, la boucle dort, un fil la réveille.
    fn poser_le_prochain_tour(&mut self) {
        let maintenant = Instant::now();
        let attendues = &mut self.depot.attendues;
        let delai = match attendues.prochain {
            Some((quand, _)) if quand > maintenant => return,
            Some((_, avant)) => (avant * 2).min(DELAI_MAX),
            None => DELAI,
        };
        attendues.prochain = Some((maintenant + delai, delai));
        if let Some(reveil) = self.lancement.reveil.clone() {
            std::thread::spawn(move || {
                std::thread::sleep(delai);
                let _ = reveil.send_event(());
            });
        }
    }

    /// **Un tour de plus, tout de suite** : on revient dans Glucose, ou le réseau revient.
    pub(crate) fn redemander_les_images(&mut self) {
        self.depot.attendues.prochain = None;
        self.depot.attendues.tour.clear();
        self.redemander_la_suite();
    }

    /// À chaque tour de la boucle : un document qu'on ouvre, ou un délai passé.
    pub(super) fn suivre_les_attendues(&mut self) {
        if self.depot.attendues.pour != self.store.identite {
            self.depot.attendues.pour.clone_from(&self.store.identite);
            if !self.depot.attendues.chargee {
                self.depot.attendues.chargee = true;
                self.depot.attendues.liste = retenues(&self.lancement.reglages);
            }
            self.redemander_les_images();
        }
        let passe = |(quand, _): (Instant, Duration)| quand <= Instant::now();
        if self.depot.attendues.prochain.is_some_and(passe) {
            self.depot.attendues.tour.clear();
            self.redemander_la_suite();
        }
    }

    /// **Les suivantes de ce tour**, quelques-unes à la fois, si leur texte est là, tel que Glucose l'avait laissé.
    pub(super) fn redemander_la_suite(&mut self) {
        let en_route = self.ui.pages.iter().filter(|p| p.en_route).count();
        let mut libres = ENSEMBLE.saturating_sub(en_route);
        for a in self.depot.attendues.liste.clone() {
            if libres == 0 {
                return;
            }
            let ici = self.texte_pose(&a.board, &a.texte).as_ref() == Some(&a.pose);
            if !ici || !self.depot.attendues.tour.insert(a.texte.clone()) {
                continue;
            }
            let rang = self.page_attendue(&a);
            if !self.ui.pages[rang].en_route {
                self.chercher_pour_la_page(rang, Voulu::Page);
                libres -= 1;
            }
        }
    }

    /// La page de cette attente : celle de cette session, ou la même, retrouvée d'un lancement d'avant.
    fn page_attendue(&mut self, a: &Attendue) -> usize {
        if let Some(rang) = self.ui.pages.iter().position(|p| p.texte == a.texte) {
            return rang;
        }
        self.ui.pages.push(PagePosee {
            board: a.board.clone(),
            adresse: a.adresse.clone(),
            // Ce que le texte dit est son lien : c'est à cela que la page se reconnaît.
            mots: Some(Mots {
                poses: a.pose.clone(),
                seuls: a.seuls.clone(),
            }),
            geste: rapatrier::numero_suivant(),
            photo: a.photo.clone(),
            texte: a.texte.clone(),
            rassemblees: None,
            lue: None,
            voulu: None,
            en_route: false,
        });
        self.ui.pages.len() - 1
    }
}

#[cfg(test)]
mod tests;
