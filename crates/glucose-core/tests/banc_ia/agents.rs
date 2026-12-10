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

/// Le portrait d'une main : longueur médiane, ressemblance médiane à son plus proche voisin, la part
/// qui passe le seuil du sûr, et la part dont le plus proche voisin est de l'autre main.
fn portrait(
    main: &str,
    qui: &[usize],
    agent: &[bool],
    mots: &[usize],
    s: &Ressemblances,
    seuil: f64,
) -> String {
    let n = agent.len();
    let mediane = |mut v: Vec<f64>| {
        v.sort_by(f64::total_cmp);
        v.get(v.len() / 2).copied().unwrap_or(0.0)
    };
    let meilleur = |i: usize| {
        (0..n)
            .filter(|&j| j != i)
            .map(|j| (f64::from(s.de_paire(i, j)), j))
            .max_by(|a, b| a.0.total_cmp(&b.0))
            .expect("au moins deux textes")
    };
    let au_dessus = qui.iter().filter(|&&i| meilleur(i).0 >= seuil).count();
    let ailleurs = qui
        .iter()
        .filter(|&&i| agent[meilleur(i).1] != agent[i])
        .count();
    format!(
        "| {main} | {} | {:.0} | {:.3} | {au_dessus} | {ailleurs} |",
        qui.len(),
        mediane(qui.iter().map(|&i| mots[i] as f64).collect()),
        mediane(qui.iter().map(|&i| meilleur(i).0).collect()),
    )
}

/// **Pourquoi ses textes restent seuls** (le 🐞 96 proposé ; fiche 322) : sur son tableau, le seuil
/// du sûr (lu sur tout le document) contre le plus proche voisin de ses textes et de ceux des agents ;
/// puis la loi sur ses textes seuls, sans ceux des agents.
#[test]
#[ignore = "le banc : bash outils/sens/banc.sh"]
fn pourquoi_ses_textes_sont_seuls() {
    use super::jeux::{dossier, jeu_public};
    use glucose_core::sens::familles::Hasard;
    let modele = glucose_core::sens::embarque().expect("le modèle se lit");
    let jeu = jeu_public("textes de son tableau", "textes-du-tableau.tsv").expect("le jeu se lit");
    let mains: Vec<bool> = std::fs::read_to_string(dossier().join("textes-du-tableau.tsv"))
        .expect("se lit")
        .lines()
        .filter_map(|l| l.split_once('\t'))
        .map(|(m, _)| m == "agent")
        .collect();
    let p = crate::plonger(modele, &jeu);
    let agent: Vec<bool> = p.rangs.iter().map(|&r| mains[r]).collect();
    let mots: Vec<usize> = (p.rangs.iter())
        .map(|&r| jeu.textes[r].split_whitespace().count())
        .collect();
    let (siens, leurs): (Vec<usize>, Vec<usize>) = (0..agent.len()).partition(|&i| !agent[i]);
    let mut sortie = String::from("# Pourquoi ses textes restent seuls (fiche 322)\n\n| ressemblance | main | textes | mots (médiane) | plus proche voisin (médiane) | au-dessus du seuil | voisin de l'autre main |\n|---|---|---|---|---|---|---|\n");
    for (nom, s) in [
        ("modèle seul", Ressemblances::de(&p.sens)),
        ("mélange, IDF du document", melange(&p, Poids::Document)),
    ] {
        let h = Hasard::de(&mut s.paires()).expect("des paires");
        let seuil = h.mediane + 2.0 * h.ecart;
        sortie += &format!("| {nom} (seuil du sûr {seuil:.3}) | | | | | | |\n");
        sortie += &(portrait("lui", &siens, &agent, &mots, &s, seuil) + "\n");
        sortie += &(portrait("agents", &leurs, &agent, &mots, &s, seuil) + "\n");
    }
    // La loi sur ses textes seuls : le seuil lu sur eux.
    let sens: Vec<Vec<f32>> = siens.iter().map(|&i| p.sens[i].clone()).collect();
    let parente = familles::parente_selon(&sens, Ressemblances::de(&sens), None);
    let en = parente.famille.iter().flatten().count();
    sortie += &format!(
        "\nSur ses {} textes seuls (modèle seul, le seuil lu sur eux) : {en} en famille.\n",
        sens.len()
    );
    println!("{sortie}");
    std::fs::write(dossier().join("seuls.md"), sortie).expect("s'écrit");
}
