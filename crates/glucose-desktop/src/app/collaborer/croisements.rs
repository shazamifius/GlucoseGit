//! **FUSION-132, ce qui se dit** (🐞 132, fiche 366) : un champ que deux mains ont changé en même
//! temps, et qu'un seul garde — l'ordre de la salle, le même pour tous. Celui dont la valeur a été
//! remplacée l'apprend : le nœud, le champ, qui. La valeur remplacée reste dans la Time Machine
//! (chaque geste reçu y entre avec son avant). Celui dont le geste l'a emporté ne voit rien changer :
//! rien à lui dire.
//!
//! Avant, une seule phrase pour tout : « le plus récent l'emporte » — sans le nœud, et fausse quand
//! un geste gardé hors ligne, plus ancien, repartait après.

use crate::commandes::dire::{entre_parentheses, majuscule};
use crate::commandes::Commande;
use glucose_core::raccourcis::Clavier;
use glucose_core::store::journal::par_propriete::{du_noeud, en_mots};
use glucose_core::store::journal::partage::Rencontre;
use glucose_core::store::journal::Main;
use glucose_core::store::{Croisement, OngletPerdu, OngletRendu, PasPerdu, Remis, Supprime};
use glucose_core::types::Project;

/// Au-delà, les autres se comptent.
const AU_PLUS: usize = 3;

/// **Ce qui n'a pas tenu**, en phrases : les gestes d'un lecteur défaits (ils priment : rien de ce
/// qu'il fait ne tient), ou ce qu'un autre a remplacé ici.
pub(super) fn ce_qui_n_a_pas_tenu(
    croisements: &[Croisement],
    projet: &Project,
    defaits: usize,
    clavier: &Clavier,
) -> Option<String> {
    if defaits > 0 {
        return Some("Ton code ne fait que regarder : ce document ne se modifie pas d'ici".into());
    }
    let mut phrases: Vec<String> = Vec::new();
    for c in croisements.iter().filter(|c| !c.ici_l_emporte) {
        let Rencontre::Conflit(nom, champs) = &c.rencontre else {
            continue;
        };
        let phrase = remplace(&qui(&c.par), &ce_qui(champs), &du_noeud(projet, nom));
        if !phrases.contains(&phrase) {
            phrases.push(phrase);
        }
    }
    let plus = phrases.len().saturating_sub(AU_PLUS);
    phrases.truncate(AU_PLUS);
    if phrases.is_empty() {
        return None;
    }
    let autres = match plus {
        0 => String::new(),
        1 => " (et 1 autre)".into(),
        n => format!(" (et {n} autres)"),
    };
    Some(format!(
        "{}{autres} : changé en même temps ici. La version d'ici reste dans la Time Machine{}.",
        phrases.join(" ; "),
        entre_parentheses(clavier, Commande::TimeMachine)
    ))
}

/// **Un texte récrit des deux côtés sans se voir** (🐞 566) : les deux sont à l'écran. Qui l'emporte et qui est à côté lisent la même
/// phrase, et celui qui regardait aussi. Retirée depuis, la version ne se dit pas.
pub(super) fn ce_qui_est_a_cote(posees: &[String], projet: &Project) -> Option<String> {
    let la = |id: &&String| projet.toutes_les_annotations().any(|a| a.id() == *id);
    let posees: Vec<&String> = posees.iter().filter(la).collect();
    match posees[..] {
        [] => None,
        [une] => {
            let noeud = le_noeud(&du_noeud(projet, une));
            let posee = if noeud.starts_with("la ") { "posée" } else { "posé" };
            Some(format!(
                "Un même texte a été changé des deux côtés, sans se voir. Rien n'est perdu : {noeud} est {posee} à côté."
            ))
        }
        _ => Some(format!(
            "{} textes ont été changés des deux côtés, sans se voir. Rien n'est perdu : l'autre version de chacun est posée à côté.",
            posees.len()
        )),
    }
}

/// **Ce qui est revenu avec les mots d'ici** (🐞 410) : qui l'avait supprimé sans les avoir lus.
pub(super) fn ce_qui_est_revenu(reposes: &[(String, Main)], projet: &Project) -> Option<String> {
    let mut par_qui: Vec<(String, Vec<&str>)> = Vec::new();
    for (id, par) in reposes {
        let nom = qui(par);
        match par_qui.iter_mut().find(|(n, _)| *n == nom) {
            Some((_, siens)) if siens.contains(&id.as_str()) => {}
            Some((_, siens)) => siens.push(id),
            None => par_qui.push((nom, vec![id])),
        }
    }
    let phrases = par_qui.iter().map(|(nom, siens)| match siens[..] {
        [un] => {
            let le = le_noeud(&du_noeud(projet, un));
            let revenu = match le.starts_with("la ") {
                true => "elle est revenue",
                false => "il est revenu",
            };
            format!("{nom} a supprimé {le} sans avoir vu tes derniers mots : {revenu}, avec eux.")
        }
        _ => format!(
            "{nom} a supprimé {} blocs sans avoir vu tes derniers mots : ils sont revenus, avec eux.",
            siens.len()
        ),
    });
    let dit: Vec<String> = phrases.collect();
    (!dit.is_empty()).then(|| dit.join("\n"))
}

/// **L'onglet où j'écrivais, supprimé par un autre** (🐞 412) : qui, lequel, et où il se retrouve.
pub(super) fn ce_qui_est_supprime(perdus: &[OngletPerdu], clavier: &Clavier) -> Option<String> {
    let phrases = perdus.iter().map(|p| {
        let quoi = if p.dossier {
            "le dossier"
        } else {
            "le tableau"
        };
        format!(
            "{} a supprimé {quoi} « {} », où tu écrivais. Tes mots sont dans la Time Machine{}.",
            qui(&p.par),
            p.nom,
            entre_parentheses(clavier, Commande::TimeMachine)
        )
    });
    let dit: Vec<String> = phrases.collect();
    (!dit.is_empty()).then(|| dit.join("\n"))
}

/// **Ce que je venais de supprimer et qui revient** (🐞 506, 507) : lequel, et pourquoi.
pub(super) fn ce_qui_devait_rester(rendus: &[OngletRendu]) -> Option<String> {
    let phrases = rendus.iter().map(|r| match r.dossier {
        true => format!(
            "« {} » est revenu : un autre dossier l'ouvre encore.",
            r.nom
        ),
        false => format!(
            "L'onglet « {} » est revenu : ce canevas n'en avait plus aucun.",
            r.nom
        ),
    });
    let dit: Vec<String> = phrases.collect();
    (!dit.is_empty()).then(|| dit.join("\n"))
}

/// **Mon `Ctrl+Z`, ou mon retour en avant, sur ce qu'un autre a supprimé** : qui, et quoi. Le pas est parti : s'il restait, il bloquerait
/// tous ceux d'avant.
pub(crate) fn rien_a_reprendre(perdu: &PasPerdu, verbe: &str) -> String {
    let quoi = match &perdu.noeuds[..] {
        [un] => le_noeud(un),
        tous => format!("{} blocs", tous.len()),
    };
    format!(
        "{} a supprimé {quoi} : rien à {verbe} ici.",
        qui(&perdu.par)
    )
}

/// **Ce que j'avais supprimé et qui revient** (🐞 568) : un autre l'a remis, avec des mots que je n'avais pas lus, ou exprès. Supprimé de
/// nouveau, il part pour de bon.
pub(super) fn ce_qui_m_est_revenu(remis: &[Remis], projet: &Project) -> Option<String> {
    let le_dernier = remis.last()?;
    let noms: std::collections::HashSet<&String> = remis.iter().map(|r| &r.id).collect();
    let par = match remis.iter().all(|r| r.par == le_dernier.par) {
        true => qui(&le_dernier.par),
        false => "on".into(),
    };
    let autres_mots = remis.iter().any(|r| r.autres_mots);
    if noms.len() > 1 {
        let avec = if autres_mots {
            ", avec d'autres mots"
        } else {
            ""
        };
        return Some(format!(
            "{} nœuds que tu avais supprimés sont revenus : {par} les a remis{avec}.",
            noms.len()
        ));
    }
    let le = le_noeud(&du_noeud(projet, &le_dernier.id));
    let (supprime, revenu, remis) = match le.starts_with("la ") {
        true => ("supprimée", "revenue", "remise"),
        false => ("supprimé", "revenu", "remis"),
    };
    let avec = match autres_mots {
        true => ", avec d'autres mots que ceux que tu avais supprimés",
        false => "",
    };
    Some(format!(
        "{} que tu avais {supprime} est {revenu} : {par} l'a {remis}{avec}.",
        majuscule(&le)
    ))
}

/// **Ce qu'un autre a supprimé sans voir ce qui venait d'y changer** (🐞 568), et qui n'est pas revenu.
pub(super) fn ce_qui_est_parti_sans_etre_vu(
    supprimes: &[Supprime],
    clavier: &Clavier,
) -> Option<String> {
    let le_dernier = supprimes.last()?;
    let un_seul = supprimes.iter().all(|s| s.par == le_dernier.par);
    let par = if un_seul {
        qui(&le_dernier.par)
    } else {
        "on".into()
    };
    let noms: std::collections::HashSet<&String> = supprimes.iter().map(|s| &s.id).collect();
    let (quoi, reste) = match noms.len() {
        1 => (le_noeud(&le_dernier.mots), "L'ancienne version reste"),
        n => (format!("{n} nœuds"), "Ils restent"),
    };
    Some(format!(
        "{} a supprimé {quoi} sans en avoir vu le dernier changement. {reste} dans la Time Machine{}.",
        majuscule(&par),
        entre_parentheses(clavier, Commande::TimeMachine)
    ))
}

/// « du texte » devient « le texte ».
fn le_noeud(du: &str) -> String {
    match du.strip_prefix("de ") {
        Some(elle) => elle.into(),
        None => du.replacen("du ", "le ", 1),
    }
}

fn remplace(qui: &str, quoi: &str, du_noeud: &str) -> String {
    format!("{qui} a remplacé {quoi} {du_noeud}")
}

/// L'auteur du geste arrivé, par son nom.
fn qui(main: &Main) -> String {
    match main {
        Main::Participant { nom, .. } => format!("« {nom} »"),
        Main::Agent(nom) => format!("l'IA « {nom} »"),
        Main::Humain => "quelqu'un".into(),
    }
}

/// Les champs, en mots, chacun une fois (la largeur et la hauteur : « la taille »).
fn ce_qui(champs: &[&str]) -> String {
    let mut mots: Vec<&str> = Vec::new();
    for m in champs.iter().map(|c| en_mots(c)) {
        if !mots.contains(&m) {
            mots.push(m);
        }
    }
    match mots.split_last() {
        Some((dernier, [])) => (*dernier).into(),
        Some((dernier, avant)) => format!("{} et {dernier}", avant.join(", ")),
        None => "un réglage".into(),
    }
}

#[cfg(test)]
#[path = "croisements/tests.rs"]
mod tests;
