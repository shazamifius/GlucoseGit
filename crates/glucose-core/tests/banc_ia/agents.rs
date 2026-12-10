//! **Les familles des agents** (le chef, 11/12 0 h 22 ; fiche 321) : l'IDF du document efface les
//! formules que les agents répètent partout (« (le chef, …, heure lue) ») ; l'IDF fixe leur donne le
//! plus fort poids. Sur les textes de son tableau, la part des familles faites surtout de textes
//! d'agents, selon le poids des lettres.

use super::ngrammes::{Idf, Poids};
use super::table_lois::melange;
use glucose_core::sens::familles::{self, Ressemblances};

/// La ligne d'une façon de comparer : familles, celles d'agents surtout, et la part des textes de
/// chaque main qui a une famille.
fn ligne(nom: &str, agent: &[bool], s: Ressemblances, sens: &[Vec<f32>]) -> String {
    let parente = familles::parente_selon(sens, s, None);
    let k = parente.famille.iter().flatten().max().map_or(0, |m| m + 1);
    let mut membres = vec![(0usize, 0usize); k];
    for (i, f) in parente.famille.iter().enumerate() {
        if let Some(f) = f {
            membres[*f].0 += 1;
            membres[*f].1 += usize::from(agent[i]);
        }
    }
    let surtout = membres.iter().filter(|(n, a)| 2 * a > *n).count();
    let que = membres.iter().filter(|(n, a)| a == n).count();
    let part = |main: bool| {
        let de: Vec<usize> = (0..agent.len()).filter(|&i| agent[i] == main).collect();
        let en = de.iter().filter(|&&i| parente.famille[i].is_some()).count();
        format!(
            "{en}/{} ({:.0} %)",
            de.len(),
            100.0 * en as f64 / de.len().max(1) as f64
        )
    };
    format!(
        "| {nom} | {k} | {surtout} ({:.0} %) | {que} | {} | {} |",
        100.0 * surtout as f64 / k.max(1) as f64,
        part(true),
        part(false)
    )
}

#[test]
#[ignore = "le banc : bash outils/sens/banc.sh"]
fn familles_des_agents() {
    use super::jeux::{dossier, jeu_public, reference};
    let modele = glucose_core::sens::embarque().expect("le modèle se lit");
    let corpus = reference().expect("docs/banc-ia/reference-wikipedia.tsv");
    let fixe = Idf::de(&corpus.textes.iter().map(String::as_str).collect::<Vec<_>>());
    let jeu = jeu_public("textes de son tableau", "textes-du-tableau.tsv")
        .expect("docs/banc-ia/textes-du-tableau.tsv : outils/sens/banc_familles.py");
    let mains: Vec<bool> = std::fs::read_to_string(dossier().join("textes-du-tableau.tsv"))
        .expect("se lit")
        .lines()
        .filter_map(|l| l.split_once('\t'))
        .map(|(m, _)| m == "agent")
        .collect();
    let p = crate::plonger(modele, &jeu);
    let agent: Vec<bool> = p.rangs.iter().map(|&r| mains[r]).collect();
    let mut sortie = String::from("# Les familles des agents (fiche 321)\n\n| ressemblance | familles | faites surtout d'agents | d'agents seulement | textes d'agents en famille | textes humains en famille |\n|---|---|---|---|---|---|\n");
    sortie += &(ligne("modèle seul", &agent, Ressemblances::de(&p.sens), &p.sens) + "\n");
    sortie += &(ligne(
        "mélange, IDF du document",
        &agent,
        melange(&p, Poids::Document),
        &p.sens,
    ) + "\n");
    sortie += &(ligne(
        "mélange, IDF fixe",
        &agent,
        melange(&p, Poids::Fixe(&fixe)),
        &p.sens,
    ) + "\n");
    sortie += &(ligne(
        "mélange, aucun IDF",
        &agent,
        melange(&p, Poids::Sans),
        &p.sens,
    ) + "\n");
    println!("{sortie}");
    std::fs::write(dossier().join("agents.md"), sortie).expect("s'écrit");
}
