//! **Qui y a accès** (fiche 732) : la première chose que dit « Partager ». L'administrateur lit la liste que tient la salle, présents
//! ou non ; un invité, à qui elle ne la donne pas, voit ceux qui sont là. Toucher quelqu'un mène à la question qui lui ferme la porte.

use super::super::appareils;
use super::super::CanevasPartage;
use super::{donner, une};
use crate::agents::publique::lien::EtatDuLien;
use crate::app::GlucoseApp;
use crate::icons::IconType;
use crate::salle::lien::appareils::{dire_qui, Appareil, Liste};
use crate::ui::neuve::panneau::Ligne;
use crate::ui::onglets::MenuDesOnglets;
use crate::ui::question::{Famille, Reponse};
use std::time::{SystemTime, UNIX_EPOCH};

/// Au-delà, une ligne dit combien d'autres, et mène à leur liste : le panneau garde la place de ses codes.
const MONTRES: usize = 3;
pub(super) const UNE_IA_PEUT: &str = "Une IA d'internet peut y entrer";

/// Ceux qui ont accès, leur rang dans la liste de la salle, sans l'appareil d'ici ni ceux à qui la porte est fermée. Les présents
/// d'abord, puis le dernier venu.
fn acces<'a>(liste: &'a Liste, moi: &str) -> Vec<(usize, &'a Appareil)> {
    let d_ici = |a: &Appareil| a.grade == "admin" && a.en_ligne && a.nom.as_deref() == Some(moi);
    let ici = liste.appareils.iter().position(d_ici);
    let tous = liste.appareils.iter().enumerate();
    let mut autres: Vec<_> = tous
        .filter(|(rang, a)| !a.banni && Some(*rang) != ici)
        .collect();
    autres.sort_by_key(|(_, a)| (!a.en_ligne, std::cmp::Reverse(a.vu)));
    autres
}

/// « Léa, Mamie et une IA » n'a pas la place : deux noms, ou un nom et combien d'autres.
fn y_ont_acces(noms: &[String]) -> String {
    match noms {
        [] => "Partagé ; personne n'est encore venu".into(),
        [un] => format!("{un} y a accès"),
        [un, deux] => format!("{un} et {deux} y ont accès"),
        [un, autres @ ..] => format!("{un} et {} autres y ont accès", autres.len()),
    }
}

fn sont_la(noms: &[String]) -> String {
    match noms {
        [] => "Partagé ; personne d'autre n'est là".into(),
        [un] => format!("{un} est là, avec toi"),
        [un, deux] => format!("{un} et {deux} sont là, avec toi"),
        [un, autres @ ..] => format!("{un} et {} autres sont là", autres.len()),
    }
}

/// Un autre de mes appareils ? Le même prénom ne suffit pas : lui seul, avec moi, peut tout.
fn a_moi(a: &Appareil, moi: &str) -> bool {
    a.grade == "admin" && a.nom.as_deref() == Some(moi)
}

/// Ceux d'une version d'avant sont là sans nom : la salle n'en dit que le nombre.
fn sans_nom(combien: u64) -> Option<Ligne> {
    let mot = match combien {
        0 => return None,
        1 => "Un Glucose plus ancien".to_string(),
        n => format!("{n} Glucose plus anciens"),
    };
    let phrase = "Sans nom · là, maintenant";
    Some(une(appareils::QUI, IconType::Personnes, &mot, phrase))
}

fn ligne_de((rang, a): (usize, &Appareil), moi: &str, maintenant: u64) -> Ligne {
    let (fait, icone) = match a.grade.as_str() {
        "admin" => ("Peut tout", IconType::Cle),
        "ecrit" => ("Écrit", IconType::Crayon),
        _ => ("Regarde", IconType::Oeil),
    };
    let quand = match a.en_ligne {
        true => Some("là, maintenant".to_string()),
        false => appareils::vu(maintenant, a.vu),
    };
    let phrase = quand.map_or_else(|| fait.to_string(), |q| format!("{fait} · {q}"));
    let nom = match a_moi(a, moi) {
        true => "Toi, sur un autre appareil".to_string(),
        false => appareils::nom(a),
    };
    // La salle ne ferme pas la porte à qui l'administre : sa ligne mène à la liste.
    let reponse = match a.grade == "admin" {
        true => appareils::QUI,
        false => Reponse::De(Famille::AppareilAFermer, rang),
    };
    une(reponse, icone, &nom, phrase)
}

impl GlucoseApp {
    /// Le titre du panneau, et une ligne par appareil qui a accès.
    pub(super) fn qui_y_a_acces(&self, cp: &CanevasPartage) -> (String, Vec<Ligne>) {
        let liste = cp.qui_entre.liste.as_ref();
        let une_ia = self.lancement.agents.publique.is_some() || self.le_canevas_a_des_ia();
        let Some(liste) = liste.filter(|_| cp.code.peut_administrer()) else {
            let la: Vec<_> = cp.presents().iter().map(|p| p.nom.clone()).collect();
            let titre = match la.is_empty() && une_ia {
                true => UNE_IA_PEUT.into(),
                false => sont_la(&la),
            };
            return (titre, Vec::new());
        };
        let (moi, autres) = (cp.qui.nom.as_str(), acces(liste, &cp.qui.nom));
        let mut noms: Vec<String> = Vec::new();
        for (_, a) in &autres {
            let nom = appareils::nom(a);
            if !a_moi(a, moi) && !noms.contains(&nom) {
                noms.push(nom);
            }
        }
        let sans_nom_seuls = noms.is_empty() && liste.anonymes > 0;
        if une_ia {
            if sans_nom_seuls {
                noms.push("Quelqu'un".into());
            }
            noms.push("une IA".into());
        }
        let titre = match &noms[..] {
            [] if sans_nom_seuls => "Quelqu'un y est, sans nom".into(),
            [ia] if ia == "une IA" => UNE_IA_PEUT.into(),
            [] if !autres.is_empty() => "Toi seul, sur tes appareils".into(),
            noms => y_ont_acces(noms),
        };
        let maintenant = (SystemTime::now().duration_since(UNIX_EPOCH))
            .map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX));
        let anciens = sans_nom(liste.anonymes);
        let place = MONTRES - usize::from(anciens.is_some());
        let montres = match autres.len() {
            n if n > place => place - 1,
            n => n,
        };
        let premiers = autres.iter().take(montres);
        let mut lignes: Vec<_> = premiers.map(|a| ligne_de(*a, moi, maintenant)).collect();
        if autres.len() > montres {
            let mot = format!("Et {} autres", autres.len() - montres);
            let phrase = "Tous ceux qui sont entrés.";
            lignes.push(une(appareils::QUI, IconType::Personnes, &mot, phrase));
        }
        lignes.extend(anciens);
        (titre, lignes)
    }

    /// **La liste se demande à l'ouverture du panneau, puis quand quelqu'un arrive ou s'en va** : jamais à chaque image.
    pub(in crate::app) fn demander_qui_a_acces(&mut self) {
        let ouvert = self.ui.onglets.menu == Some(MenuDesOnglets::Partager);
        let Some(cp) = self.lancement.agents.partage.as_mut() else {
            return;
        };
        if !ouvert {
            cp.qui_entre.demandee_avec = None;
            return;
        }
        let relie = cp.lien.etat() == EtatDuLien::Relie && donner::la_salle_existe(cp);
        if !relie || !cp.code.peut_administrer() {
            return;
        }
        let la: Vec<String> = cp.presents_par_marque().map(str::to_string).collect();
        if cp.qui_entre.demandee_avec.as_ref() != Some(&la) {
            cp.qui_entre.demandee_avec = Some(la);
            self.dire_a_la_salle(dire_qui());
        }
    }
}
