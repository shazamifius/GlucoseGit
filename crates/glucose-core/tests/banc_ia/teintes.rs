//! **Les teintes stables, avant de coder** (le chef, 10/12 23 h 59 ; fiche 321) : la teinte d'une
//! famille serait l'angle de son centre de sens sur un plan fixe — les deux premières composantes
//! principales d'un corpus, figées une fois. Le doute (fiche 316) : un plan fixe peut tasser les
//! familles d'un même document dans un arc étroit. On le mesure sur les familles de son tableau.

/// Un plan fixe : le centre du corpus et ses deux premières directions principales.
pub struct Plan {
    pub moyenne: Vec<f64>,
    pub u: Vec<f64>,
    pub v: Vec<f64>,
    /// La part de la variance du corpus que le plan garde.
    pub part: f64,
}

fn produit(a: &[f64], b: &[f64]) -> f64 {
    a.iter().zip(b).map(|(x, y)| x * y).sum()
}

/// La direction propre dominante de `cov` (d × d), hors des directions `deja` (puissance itérée,
/// départ fixe : le même plan à chaque calcul).
fn puissance(cov: &[f64], d: usize, deja: &[&[f64]]) -> (Vec<f64>, f64) {
    let mut x: Vec<f64> = (0..d).map(|k| 1.0 + (k as f64 * 0.618).fract()).collect();
    let mut valeur = 0.0;
    for _ in 0..2000 {
        for p in deja {
            let c = produit(&x, p);
            x.iter_mut().zip(p.iter()).for_each(|(a, b)| *a -= c * b);
        }
        let y: Vec<f64> = (0..d)
            .map(|i| produit(&cov[i * d..(i + 1) * d], &x))
            .collect();
        valeur = produit(&y, &y).sqrt();
        x = y
            .iter()
            .map(|a| a / valeur.max(f64::MIN_POSITIVE))
            .collect();
    }
    (x, valeur)
}

/// **Le plan d'un corpus** : ses deux premières composantes principales.
pub fn plan_de(sens: &[Vec<f32>]) -> Plan {
    let d = sens[0].len();
    let n = sens.len() as f64;
    let moyenne: Vec<f64> = (0..d)
        .map(|k| sens.iter().map(|s| f64::from(s[k])).sum::<f64>() / n)
        .collect();
    let mut cov = vec![0f64; d * d];
    for s in sens {
        let c: Vec<f64> = (0..d).map(|k| f64::from(s[k]) - moyenne[k]).collect();
        for i in 0..d {
            for j in 0..d {
                cov[i * d + j] += c[i] * c[j] / n;
            }
        }
    }
    let total: f64 = (0..d).map(|i| cov[i * d + i]).sum();
    let (u, a) = puissance(&cov, d, &[]);
    let (v, b) = puissance(&cov, d, &[&u]);
    Plan {
        moyenne,
        u,
        v,
        part: (a + b) / total,
    }
}

/// L'angle d'un centre de sens sur le plan (radians, dans [0, 2π)), et la part du centre (écarté de
/// la moyenne) qui tient dans le plan — petite, l'angle n'est que du bruit.
pub fn angle(plan: &Plan, centre: &[f64]) -> (f64, f64) {
    let c: Vec<f64> = centre
        .iter()
        .zip(&plan.moyenne)
        .map(|(a, m)| a - m)
        .collect();
    let (x, y) = (produit(&c, &plan.u), produit(&c, &plan.v));
    let norme = produit(&c, &c).sqrt();
    (
        y.atan2(x).rem_euclid(std::f64::consts::TAU),
        (x * x + y * y).sqrt() / norme.max(f64::MIN_POSITIVE),
    )
}

/// **L'étalement de teintes sur le cercle** : l'arc qui les contient toutes, le plus petit écart
/// entre deux voisines, l'écart médian (en degrés), et la longueur résultante moyenne R (1 : toutes
/// au même angle ; 0 : étalées).
pub fn etalement(angles: &[f64]) -> (f64, f64, f64, f64) {
    let mut a: Vec<f64> = angles.iter().map(|x| x.to_degrees()).collect();
    a.sort_by(f64::total_cmp);
    let n = a.len();
    let mut ecarts: Vec<f64> = (0..n)
        .map(|k| (a[(k + 1) % n] - a[k]).rem_euclid(360.0))
        .collect();
    if n == 1 {
        ecarts = vec![360.0];
    }
    ecarts.sort_by(f64::total_cmp);
    let (sx, sy) = angles
        .iter()
        .fold((0.0, 0.0), |(x, y), t| (x + t.cos(), y + t.sin()));
    (
        360.0 - ecarts[n - 1],
        ecarts[0],
        ecarts[n / 2],
        (sx * sx + sy * sy).sqrt() / n as f64,
    )
}

/// Les centres de sens de chaque groupe d'un jeu plongé (la moyenne de ses textes).
fn centres(p: &crate::Plonge) -> Vec<(usize, Vec<f64>)> {
    let mut sommes: std::collections::BTreeMap<usize, (usize, Vec<f64>)> = Default::default();
    for (k, &r) in p.rangs.iter().enumerate() {
        let (n, s) = sommes
            .entry(p.jeu.groupes[r])
            .or_insert((0, vec![0.0; p.sens[k].len()]));
        *n += 1;
        s.iter_mut()
            .zip(&p.sens[k])
            .for_each(|(a, b)| *a += f64::from(*b));
    }
    sommes
        .into_values()
        .map(|(n, s)| (n, s.into_iter().map(|x| x / n as f64).collect()))
        .collect()
}

/// **L'égalisation** : chaque angle remplacé par son rang parmi les angles des textes du corpus
/// (fixes eux aussi) — le cercle du corpus, étalé.
fn egaliser(corpus: &[f64], a: f64) -> f64 {
    let rang = corpus.partition_point(|&x| x < a);
    std::f64::consts::TAU * rang as f64 / corpus.len() as f64
}

/// La ligne d'un jeu sous un plan (égalisé sur ces angles du corpus, rangés, s'il y en a).
fn ligne(nom_plan: &str, p: &crate::Plonge, plan: &Plan, egal: Option<&[f64]>) -> String {
    let c = centres(p);
    let lus: Vec<(f64, f64)> = c.iter().map(|(_, centre)| angle(plan, centre)).collect();
    let angles: Vec<f64> = (lus.iter())
        .map(|l| egal.map_or(l.0, |e| egaliser(e, l.0)))
        .collect();
    let mut parts: Vec<f64> = lus.iter().map(|l| l.1).collect();
    parts.sort_by(f64::total_cmp);
    let (arc, petit, median, r) = etalement(&angles);
    format!(
        "| {nom_plan} | {} | {} | {arc:.0}° | {petit:.1}° | {median:.1}° (régulier : {:.1}°) | {r:.2} | {:.0} % |",
        p.jeu.nom,
        c.len(),
        360.0 / c.len() as f64,
        100.0 * parts[parts.len() / 2],
    )
}

#[test]
#[ignore = "le banc : bash outils/sens/banc.sh"]
fn teintes_stables() {
    use super::jeux::{jeu_public, reference, ses_notes};
    let modele = glucose_core::sens::embarque().expect("le modèle se lit");
    let corpus = reference().expect("docs/banc-ia/reference-wikipedia.tsv");
    let public: Vec<_> = [
        jeu_public("AlloProf", "alloprof.tsv"),
        jeu_public("HAL", "hal.tsv"),
    ]
    .into_iter()
    .flatten()
    .collect();
    let wiki = crate::plonger(modele, &corpus);
    let tous: Vec<Vec<f32>> = (public.iter().flat_map(|j| crate::plonger(modele, j).sens))
        .chain(wiki.sens.iter().cloned())
        .collect();
    let plans = [
        ("Wikipédia (563)", plan_de(&wiki.sens)),
        ("AlloProf + HAL + Wikipédia", plan_de(&tous)),
    ];
    let jeux: Vec<_> = [
        jeu_public("les familles de son tableau", "familles-du-tableau.tsv"),
        ses_notes(),
        jeu_public("ses citations de VISION", "vision.tsv"),
        jeu_public("AlloProf", "alloprof.tsv"),
    ]
    .into_iter()
    .flatten()
    .collect();
    let mut sortie = String::from("# Les teintes stables : le tassement (fiche 321)\n\n");
    for (nom, plan) in &plans {
        sortie += &format!(
            "- plan « {nom} » : {:.0} % de la variance du corpus\n",
            100.0 * plan.part
        );
    }
    sortie += "\n| plan | jeu | familles | arc qui les contient | plus petit écart | écart médian | R | part du centre dans le plan (médiane) |\n|---|---|---|---|---|---|---|---|\n";
    for jeu in &jeux {
        let p = crate::plonger(modele, jeu);
        for (k, (nom, plan)) in plans.iter().enumerate() {
            sortie += &(ligne(nom, &p, plan, None) + "\n");
            let corpus = if k == 0 { &wiki.sens } else { &tous };
            let mut e: Vec<f64> = corpus
                .iter()
                .map(|v| angle(plan, &v.iter().map(|&x| f64::from(x)).collect::<Vec<_>>()).0)
                .collect();
            e.sort_by(f64::total_cmp);
            sortie += &(ligne(&format!("{nom}, égalisé"), &p, plan, Some(&e)) + "\n");
        }
        // Le plan du jeu lui-même (non fixe : il change quand on écrit) — ce qu'un plan à deux
        // dimensions peut faire au mieux.
        let propre = plan_de(&p.sens);
        sortie += &(ligne("le sien (non fixe)", &p, &propre, None) + "\n");
    }
    println!("{sortie}");
    std::fs::write(super::jeux::dossier().join("teintes.md"), sortie).expect("s'écrit");
}
