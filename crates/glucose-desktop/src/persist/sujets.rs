//! **« Est-ce le même sujet ? »** (fiche 504) : un document qu'on importe porte un domaine du même nom
//! qu'un domaine d'ici, né ailleurs. Le noyau refuse l'import et rend ces noms
//! ([`glucose_core::store::Homonyme`]) ; ici, on les demande.
//!
//! * **Une seule question pour tout l'import**, qui liste les noms avec ce qu'ils disent de chaque
//!   côté. « Non » fait préciser le mot (DOM-4).
//! * **Rien n'entre avant la réponse** : ce qu'on a lu attend ici, hors du document. Renoncer n'a donc
//!   rien à défaire, et accepter reste un seul geste.
//! * Plusieurs documents lâchés ensemble attendent l'un après l'autre.
//! * **Coller des nœuds d'un autre document** suit la même règle et pose la même question.

use crate::agents::lecture::premiere_phrase;
use crate::app::GlucoseApp;
use crate::interactions::clipboard::lot::LotLu;
use crate::ui::question::{Champ, Question, Reponse, Suite};
use glucose_core::persist::histoire::Ouvert;
use glucose_core::persist::json_canvas::{Canevas, Ne};
use glucose_core::persist::tauri;
use glucose_core::store::{Homonyme, Reponses, Sujet};
use glucose_core::text::Selection;
use glucose_core::types::{Annotation, Domain, Project};
use std::collections::VecDeque;
use std::path::PathBuf;

/// Les noms que la question montre au plus ; au-delà, elle dit combien il en reste.
const MONTRES: usize = 8;
/// Ce qu'on cite d'un texte, en caractères : de quoi reconnaître le sujet.
const CITES: usize = 60;

/// **Ce qui a été lu et n'est pas encore entré.**
pub(crate) enum Contenu {
    Glucose(PathBuf, Box<Ouvert>),
    /// Sa valeur telle que lue, et ce que Glucose y comprend.
    Tauri(PathBuf, (tauri::Valeur, usize), Box<Project>),
    Canevas(Box<Canevas>, Vec<Ne>),
    /// Des nœuds copiés d'un autre document, à coller.
    Lot(Box<LotLu>),
}

impl Contenu {
    fn domaines(&self) -> &[Domain] {
        match self {
            Self::Glucose(_, o) => &o.projet.domains,
            Self::Tauri(_, _, p) => &p.domains,
            Self::Canevas(c, _) => &c.domaines,
            Self::Lot(l) => l.domaines(),
        }
    }

    /// Ce qu'on en fait : le verbe des boutons, et où en est ce qu'il apporte.
    fn mots(&self) -> [&'static str; 2] {
        match self {
            Self::Lot(_) => ["coller", "collé"],
            _ => ["importer", "importé"],
        }
    }

    /// Ce que dit le premier texte qui porte ce domaine.
    fn exemple(&self, id: &str) -> Option<String> {
        match self {
            Self::Glucose(_, o) => exemple(o.projet.toutes_les_annotations(), id),
            Self::Tauri(_, _, p) => exemple(p.toutes_les_annotations(), id),
            Self::Lot(l) => exemple(l.projet().toutes_les_annotations(), id),
            Self::Canevas(c, nes) => {
                let lues = nes.iter().filter_map(|ne| match ne {
                    Ne::Carte(a) => Some(&**a),
                    Ne::Photo(_) => None,
                });
                exemple(c.cartes().chain(lues), id)
            }
        }
    }
}

fn exemple<'a>(mut parmi: impl Iterator<Item = &'a Annotation>, id: &str) -> Option<String> {
    parmi.find_map(|a| {
        let porte = a.domains().iter().any(|d| d.domain_id == id);
        let texte = a.own_text().filter(|_| porte)?;
        let phrase = premiere_phrase(&texte)?;
        let court: String = phrase.chars().take(CITES).collect();
        let coupe = if court.len() < phrase.len() {
            "…"
        } else {
            ""
        };
        Some(format!("« {court}{coupe} »"))
    })
}

/// **Un import qui attend** : ce qu'il apporte, les noms à régler, et ce qu'on a tapé pour les préciser.
pub struct EnAttente {
    nom: String,
    contenu: Contenu,
    homonymes: Vec<Homonyme>,
    /// On précise les noms : ce qui est dans le champ, et pourquoi il ne va pas.
    precise: Option<(String, Option<String>)>,
}

impl EnAttente {
    fn titre(&self) -> String {
        match self.contenu {
            Contenu::Lot(_) => "Coller des nœuds d'un autre document".into(),
            _ => format!("Importer « {} »", self.nom),
        }
    }
}

pub type Imports = VecDeque<EnAttente>;

/// Un nom en double est apparu entre la réponse et le geste : rien n'est entré.
pub(crate) fn pas_entre(nom: &str) -> String {
    format!("« {nom} » n'est pas entré : un de ses domaines porte un nom d'ici. Réessaie.")
}

/// Le signe qui sépare les noms dans le champ : le premier qu'aucun d'eux ne contient.
fn separateur(homonymes: &[Homonyme]) -> char {
    let libre = |c: &char| !homonymes.iter().any(|h| h.nom.contains(*c));
    [';', '|', '/', '\\'].into_iter().find(libre).unwrap_or(';')
}

/// **Les noms tapés, lus** : un nom changé est un autre sujet, un nom laissé tel quel rejoint celui
/// d'ici. Refusé si rien n'a changé : on avait répondu « non ».
fn lire_les_noms(homonymes: &[Homonyme], tape: &str) -> Result<Vec<Sujet>, String> {
    let separateur = separateur(homonymes);
    let noms: Vec<&str> = match homonymes.len() {
        1 => vec![tape.trim()],
        _ => tape.split(separateur).map(str::trim).collect(),
    };
    if noms.len() != homonymes.len() {
        return Err(format!(
            "Il faut {} noms, dans le même ordre, séparés par « {separateur} ».",
            homonymes.len()
        ));
    }
    let sujets = homonymes.iter().zip(noms).map(|(h, nom)| {
        if nom == h.nom.trim() {
            Sujet::LeMeme
        } else {
            Sujet::Autre(nom.to_string())
        }
    });
    let sujets: Vec<Sujet> = sujets.collect();
    if sujets.iter().all(|s| *s == Sujet::LeMeme) {
        return Err("Aucun nom n'a changé.".into());
    }
    Ok(sujets)
}

impl GlucoseApp {
    /// **Fait entrer ce qu'on vient de lire**, ou le garde le temps d'une question.
    pub(crate) fn faire_entrer(&mut self, nom: String, contenu: Contenu) {
        let instant = super::now_millis();
        let sans_reponse = Reponses {
            instant,
            ..Reponses::default()
        };
        let homonymes = self.homonymes(&contenu, &sans_reponse);
        if homonymes.is_empty() {
            return self.poser_l_import(&nom, contenu, &sans_reponse);
        }
        self.disque.imports.push_back(EnAttente {
            nom,
            contenu,
            homonymes,
            precise: None,
        });
        self.sonder();
    }

    /// Les noms de ce contenu qu'il reste à régler.
    fn homonymes(&self, contenu: &Contenu, reponses: &Reponses) -> Vec<Homonyme> {
        let domaines = contenu.domaines();
        match contenu {
            Contenu::Lot(l) => (self.store).homonymes_au_collage(domaines, l.provenance, reponses),
            _ => self.store.homonymes_a_l_import(domaines, reponses),
        }
    }

    fn poser_l_import(&mut self, nom: &str, contenu: Contenu, reponses: &Reponses) {
        match contenu {
            Contenu::Glucose(chemin, ouvert) => {
                let mut projet = ouvert.projet.clone();
                self.placer_les_images(&mut projet, &ouvert, &chemin);
                self.reprendre_ses_videos(&projet, &chemin);
                self.poser_un_document((projet, 0), nom, reponses);
            }
            Contenu::Tauri(chemin, lu, _) => {
                let (projet, importe) = self.placer_un_document_tauri(&chemin, lu);
                self.poser_un_document((projet, importe.manquantes), nom, reponses);
            }
            Contenu::Canevas(c, nes) => self.poser_le_canevas((*c, nes), nom, reponses),
            Contenu::Lot(lot) => self.coller_le_lot_lu(*lot, nom, reponses),
        }
    }

    /// **À chaque tour de la boucle** : la question se pose quand l'écran est libre.
    pub(crate) fn suivre_les_imports(&mut self) {
        let libre = self.ui.question.is_none() && self.editing_session.is_none();
        let Some(e) = self.disque.imports.front().filter(|_| libre) else {
            return;
        };
        let question = match &e.precise {
            None => self.question_des_sujets(e),
            Some((tape, refus)) => question_des_noms(e, tape, refus.as_deref()),
        };
        self.demander(question, Suite::Sujets);
    }

    fn question_des_sujets(&self, e: &EnAttente) -> Question {
        let ligne = |h: &Homonyme| {
            let ici = self.store.trouver_un_domaine(&h.nom);
            let ici = ici.and_then(|d| exemple(self.store.project.toutes_les_annotations(), &d.id));
            let la_bas = e.contenu.exemple(&h.id);
            let dits = [("ici", ici), (e.contenu.mots()[1], la_bas)];
            let dits = dits.map(|(ou, dit)| dit.map(|d| format!("\n   {ou} : {d}")));
            let dits: String = dits.into_iter().flatten().collect();
            format!("• {}{dits}", h.nom)
        };
        let n = e.homonymes.len();
        let mut lignes: Vec<String> = e.homonymes.iter().take(MONTRES).map(ligne).collect();
        if n > MONTRES {
            lignes.push(format!("… et {} autres", n - MONTRES));
        }
        let [quoi, demande, oui, non] = match n {
            1 => [
                "Un domaine de ce nom existe déjà, et il est né ailleurs :",
                "Est-ce le même sujet ?",
                "Oui, le même sujet",
                "Non, préciser le mot…",
            ],
            _ => [
                "Des domaines de ces noms existent déjà, et ils sont nés ailleurs :",
                "Est-ce que ce sont les mêmes sujets ?",
                "Oui, tous les mêmes",
                "Non, préciser les mots…",
            ],
        };
        Question {
            titre: e.titre(),
            texte: format!("{quoi}\n\n{}\n\n{demande}", lignes.join("\n")),
            choix: vec![
                (oui.into(), Reponse::Oui),
                (non.into(), Reponse::Non),
                (format!("Ne pas {}", e.contenu.mots()[0]), Reponse::Annuler),
            ],
            ..Default::default()
        }
    }

    /// La réponse ; `champ` : les noms précisés, s'il y en avait à écrire.
    pub(crate) fn repondre_aux_sujets(&mut self, reponse: Reponse, champ: Option<String>) {
        let Some(mut e) = self.disque.imports.pop_front() else {
            return;
        };
        let sujets = match (reponse, champ) {
            (Reponse::Oui, None) => Ok(vec![Sujet::LeMeme; e.homonymes.len()]),
            (Reponse::Oui, Some(tape)) => {
                let lus = self.noms_libres(&e.homonymes, &tape);
                e.precise = Some((tape, lus.as_ref().err().cloned()));
                lus.map_err(|_| ())
            }
            (Reponse::Non, None) => {
                let noms: Vec<&str> = e.homonymes.iter().map(|h| h.nom.as_str()).collect();
                let entre = format!(" {} ", separateur(&e.homonymes));
                e.precise = Some((noms.join(&entre), None));
                Err(())
            }
            (Reponse::Non, Some(_)) => {
                e.precise = None;
                Err(())
            }
            _ => return self.sonder(),
        };
        match sujets {
            Ok(sujets) => self.accorder_l_import(e, sujets),
            Err(()) => self.disque.imports.push_front(e),
        }
        self.sonder();
    }

    /// Les noms tapés, si aucun n'est déjà pris — ici, ou dans un fichier que Glucose connaît.
    fn noms_libres(&self, homonymes: &[Homonyme], tape: &str) -> Result<Vec<Sujet>, String> {
        let sujets = lire_les_noms(homonymes, tape)?;
        let pris = sujets.iter().find_map(|s| match s {
            Sujet::Autre(nom) => self.question_du_nom(nom, None),
            Sujet::LeMeme => None,
        });
        pris.map_or(Ok(sujets), Err)
    }

    /// **Avec ces réponses, il entre** ; un nom que le noyau refuse encore se redemande, avec sa raison.
    fn accorder_l_import(&mut self, mut e: EnAttente, sujets: Vec<Sujet>) {
        let ids = e.homonymes.iter().map(|h| h.id.clone());
        let reponses = Reponses {
            instant: super::now_millis(),
            sujets: ids.zip(sujets).collect(),
        };
        let restent = self.homonymes(&e.contenu, &reponses);
        if restent.is_empty() {
            return self.poser_l_import(&e.nom, e.contenu, &reponses);
        }
        match (
            restent.iter().find_map(|h| h.refus.as_ref()),
            &mut e.precise,
        ) {
            (Some(refus), Some((_, dit))) => *dit = Some(refus.to_string()),
            // Un domaine né ici pendant la question (un agent, un autre appareil) : elle se repose, entière.
            _ => {
                e.homonymes = self.homonymes(&e.contenu, &Reponses::default());
                e.precise = None;
            }
        }
        self.disque.imports.push_front(e);
    }
}

/// **« Non »** : préciser le mot. Une seule ligne pour tous les noms.
fn question_des_noms(e: &EnAttente, tape: &str, refus: Option<&str>) -> Question {
    let premier = e.homonymes.first().map_or("", |h| h.nom.as_str());
    let mut texte = match e.homonymes.len() {
        1 => format!("De quel sujet parle-t-il ? Précise le mot : « {premier} … »."),
        _ => format!(
            "Précise les mots qui parlent d'autre chose : « {premier} … ». Un nom laissé tel quel \
             rejoint le domaine d'ici."
        ),
    };
    if let Some(refus) = refus {
        texte = format!("{refus}\n\n{texte}");
    }
    let accepter = match e.contenu {
        Contenu::Lot(_) => "Coller",
        _ => "Importer",
    };
    Question {
        titre: e.titre(),
        texte,
        champ: Some(Champ {
            texte: tape.to_string(),
            selection: Selection::at(tape.len()),
        }),
        choix: vec![
            (accepter.into(), Reponse::Oui),
            ("Retour".into(), Reponse::Non),
            (format!("Ne pas {}", e.contenu.mots()[0]), Reponse::Annuler),
        ],
        ..Default::default()
    }
}

#[cfg(test)]
mod tests;
